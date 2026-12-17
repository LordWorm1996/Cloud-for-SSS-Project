use serde_json::{Value, json};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const REGION: &str = "eu-north-1";
const PROFILE: &str = "sss-bundle";
const WHOAMI: [&str; 6] = [
    "sts",
    "get-caller-identity",
    "--query",
    "Account",
    "--output",
    "text",
];
const INIT: [&str; 2] = ["init", "-input=false"];
const APPLY: [&str; 3] = ["apply", "-input=false", "-auto-approve"];
const DESTROY: [&str; 3] = ["destroy", "-input=false", "-auto-approve"];

type Result<T> = std::result::Result<T, String>;

fn cmd(program: &str, args: &[&str]) -> Command {
    let mut c = Command::new(program);
    c.args(args);
    for var in [
        "AWS_ACCESS_KEY_ID",
        "AWS_SECRET_ACCESS_KEY",
        "AWS_SESSION_TOKEN",
        "AWS_PROFILE",
    ] {
        c.env_remove(var);
    }
    c.envs([
        ("AWS_REGION", REGION),
        ("AWS_DEFAULT_REGION", REGION),
        ("AWS_PAGER", ""),
    ]);
    c
}

fn sss(program: &str, args: &[&str]) -> Command {
    let mut c = cmd(program, args);
    c.env("AWS_PROFILE", PROFILE);
    c
}

fn terraform(dir: &Path, args: &[&str]) -> Command {
    let mut c = sss("terraform", args);
    c.current_dir(dir);
    c
}

fn run(mut c: Command) -> Result<()> {
    match c.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{c:?} exited with {s}")),
        Err(e) => Err(format!("Could not start {c:?}: {e}")),
    }
}

fn read(mut c: Command) -> Result<String> {
    let out = c.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().into())
}

fn prompt(text: &str) -> Result<String> {
    print!("{text}");
    io::stdout().flush().ok();
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|e| e.to_string())?;
    Ok(answer.trim().into())
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

fn tf_dir() -> PathBuf {
    root().join("INFRA/terraform")
}

fn main_tf(args: &[&str]) -> Command {
    let mut c = terraform(&tf_dir(), args);
    c.env("TF_VAR_region", REGION)
        .env("TF_VAR_app_path", root().join("APP"));
    c
}

fn init_main(bucket: &str) -> Result<()> {
    println!("Initializing main Terraform configuration...");
    let backend = format!("bucket={bucket}");
    run(main_tf(&[
        "init",
        "-input=false",
        "-reconfigure",
        "-backend-config",
        &backend,
    ]))
}

fn deploy() -> Result<()> {
    let tf = tf_dir();
    let bootstrap = tf.join("bootstrap");

    if read(cmd("aws", &WHOAMI)).is_err() {
        println!("Your browser will open. Sign in there, then come back.");
        run(cmd("aws", &["login", "--region", REGION]))?;
    }
    let account = read(cmd("aws", &WHOAMI))?;

    let question = format!("This will create resources in AWS account {account}. Continue? (y/n) ");
    if !prompt(&question)?.eq_ignore_ascii_case("y") {
        return Err("Cancelled. Nothing was changed.".into());
    }

    let helper = "aws configure export-credentials --profile default --format process";
    run(cmd(
        "aws",
        &[
            "configure",
            "set",
            "credential_process",
            helper,
            "--profile",
            PROFILE,
        ],
    ))?;

    let bucket = format!("cloud-for-sss-tfstate-{account}");
    println!("Preparing Terraform state bucket {bucket}...");
    run(terraform(&bootstrap, &INIT))?;
    let mut apply = terraform(&bootstrap, &APPLY);
    apply.env("TF_VAR_state_bucket", &bucket);
    run(apply)?;

    init_main(&bucket)?;

    println!("Deploying (this can take 10 minutes)...");
    run(main_tf(&APPLY))?;
    println!(
        "\nDeployed! Open {}",
        read(main_tf(&["output", "-raw", "frontend_url"]))?
    );
    Ok(())
}

fn empty_bucket(bucket: &str) -> Result<()> {
    let args = [
        "s3api",
        "list-object-versions",
        "--bucket",
        bucket,
        "--output",
        "json",
    ];
    let page: Value = serde_json::from_str(&read(sss("aws", &args))?).map_err(|e| e.to_string())?;

    let objects: Vec<Value> = ["Versions", "DeleteMarkers"]
        .iter()
        .filter_map(|field| page[*field].as_array())
        .flatten()
        .map(|item| json!({ "Key": item["Key"], "VersionId": item["VersionId"] }))
        .collect();

    let file = std::env::temp_dir().join(format!("sss-delete-{}.json", std::process::id()));
    let file_arg = format!("file://{}", file.display());
    for batch in objects.chunks(1000) {
        let request = json!({ "Objects": batch, "Quiet": true });
        std::fs::write(&file, request.to_string()).map_err(|e| e.to_string())?;
        let result = run(sss(
            "aws",
            &[
                "s3api",
                "delete-objects",
                "--bucket",
                bucket,
                "--delete",
                &file_arg,
            ],
        ));
        let _ = std::fs::remove_file(&file);
        result?;
    }
    Ok(())
}

fn destroy_all() -> Result<()> {
    let bootstrap = tf_dir().join("bootstrap");
    let account = read(sss("aws", &WHOAMI))?;
    let bucket = format!("cloud-for-sss-tfstate-{account}");

    println!("WARNING: This will destroy the project's AWS infrastructure.");
    println!("AWS account: {account}");
    println!("Terraform state bucket: {bucket}");
    if prompt("Type DESTROY to continue: ")? != "DESTROY" {
        return Err("Cancelled. Nothing was changed.".into());
    }

    init_main(&bucket)?;

    println!("\n1/5 Emptying project files bucket...");
    empty_bucket(&format!("cloud-for-sss-{account}-files"))?;

    println!("\n2/5 Destroying main infrastructure...");
    run(main_tf(&DESTROY))?;

    println!("\n3/5 Removing all versions from the state bucket...");
    empty_bucket(&bucket)?;

    println!("\n4/5 Initializing bootstrap Terraform...");
    run(terraform(&bootstrap, &INIT))?;

    println!("\n5/5 Destroying the state bucket...");
    let mut destroy = terraform(&bootstrap, &DESTROY);
    destroy.env("TF_VAR_state_bucket", &bucket);
    run(destroy)?;

    println!("\nProject infrastructure and Terraform state bucket destroyed.");
    Ok(())
}

fn main() {
    println!("1. Deploy\n2. Destroy everything");
    let result = prompt("Choose: ").and_then(|choice| match choice.as_str() {
        "1" => deploy(),
        "2" => destroy_all(),
        _ => Err("Invalid choice.".into()),
    });

    if let Err(message) = result {
        eprintln!("\n{message}");
        std::process::exit(1);
    }
}
