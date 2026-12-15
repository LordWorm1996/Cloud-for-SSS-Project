use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

const REGION: &str = "eu-north-1";
const PROFILE: &str = "sss-bundle";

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
    c.env("AWS_REGION", REGION)
        .env("AWS_DEFAULT_REGION", REGION)
        .env("AWS_PAGER", "");
    c
}

fn run(mut c: Command) -> Result<()> {
    let description = format!("{c:?}");
    match c.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{description} exited with {s}")),
        Err(e) => Err(format!("Could not start {description}: {e}")),
    }
}

fn read(mut c: Command) -> Result<String> {
    let out = c.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).to_string())
    }
}

fn deploy() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("Bad folder")?;
    let tf_dir = root.join("INFRA/terraform");
    let bootstrap_dir = tf_dir.join("bootstrap");
    let app = root.join("APP");

    let whoami = [
        "sts",
        "get-caller-identity",
        "--query",
        "Account",
        "--output",
        "text",
    ];
    if read(cmd("aws", &whoami)).is_err() {
        println!("Your browser will open. Sign in there, then come back.");
        run(cmd("aws", &["login", "--region", REGION]))?;
    }
    let account = read(cmd("aws", &whoami))?;

    print!("This will create resources in AWS account {account}. Continue? (y/n) ");
    io::stdout().flush().ok();
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|e| e.to_string())?;
    if !answer.trim().eq_ignore_ascii_case("y") {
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

    let state_bucket = format!("cloud-for-sss-tfstate-{account}");
    let profile = |mut c: Command| {
        c.env("AWS_PROFILE", PROFILE)
            .env("AWS_REGION", REGION)
            .env("AWS_DEFAULT_REGION", REGION);
        c
    };

    let bucket_exists = {
        let mut c = cmd("aws", &["s3api", "head-bucket", "--bucket", &state_bucket]);
        c = profile(c);
        c.status().map(|s| s.success()).unwrap_or(false)
    };

    println!("Preparing Terraform state bucket {state_bucket}...");
    let mut bootstrap_init = cmd("terraform", &["init", "-input=false"]);
    bootstrap_init.current_dir(&bootstrap_dir);
    run(profile(bootstrap_init))?;

    let mut bootstrap_apply = cmd("terraform", &["apply", "-input=false", "-auto-approve"]);
    bootstrap_apply
        .current_dir(&bootstrap_dir)
        .env(
            "TF_VAR_create_bucket",
            if bucket_exists { "false" } else { "true" },
        )
        .env("TF_VAR_state_bucket", &state_bucket);
    run(profile(bootstrap_apply))?;

    let terraform = |args: &[&str]| {
        let mut c = cmd("terraform", args);
        c.current_dir(&tf_dir)
            .env("AWS_PROFILE", PROFILE)
            .env("TF_VAR_region", REGION)
            .env("TF_VAR_app_path", &app);
        c
    };

    println!("Initializing main Terraform configuration...");
    let backend = format!("bucket={state_bucket}");
    run(terraform(&[
        "init",
        "-input=false",
        "-reconfigure",
        "-backend-config",
        &backend,
    ]))?;

    println!("Deploying (this can take 10 minutes)...");
    run(terraform(&["apply", "-input=false", "-auto-approve"]))?;
    println!(
        "\nDeployed! Open {}",
        read(terraform(&["output", "-raw", "frontend_url"]))?
    );
    Ok(())
}

fn main() {
    if let Err(message) = deploy() {
        eprintln!("\n{message}\n\nError during runtime, fix the error and re-run, exiting...");
        std::process::exit(1);
    }
}
