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

    println!("Preparing Terraform state bucket {state_bucket}...");

    let mut bootstrap_init = cmd("terraform", &["init", "-input=false"]);
    bootstrap_init.current_dir(&bootstrap_dir);
    run(profile(bootstrap_init))?;

    let mut bootstrap_apply = cmd("terraform", &["apply", "-input=false", "-auto-approve"]);

    bootstrap_apply
        .current_dir(&bootstrap_dir)
        .env("TF_VAR_create_bucket", "true")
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

fn empty_bucket(bucket: &str) -> Result<()> {
    use serde_json::{Value, json};
    use std::fs;

    let mut key_marker = String::new();
    let mut version_marker = String::new();

    loop {
        let mut args = vec![
            "s3api".to_string(),
            "list-object-versions".to_string(),
            "--bucket".to_string(),
            bucket.to_string(),
            "--output".to_string(),
            "json".to_string(),
        ];

        if !key_marker.is_empty() {
            args.extend(["--key-marker".into(), key_marker.clone()]);
        }
        if !version_marker.is_empty() {
            args.extend(["--version-id-marker".into(), version_marker.clone()]);
        }

        let mut c = cmd("aws", &[]);
        c.args(&args)
            .env("AWS_PROFILE", PROFILE)
            .env("AWS_REGION", REGION)
            .env("AWS_DEFAULT_REGION", REGION);

        let output = c.output().map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }

        let page: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;

        let mut objects = Vec::new();

        for field in ["Versions", "DeleteMarkers"] {
            if let Some(items) = page[field].as_array() {
                for item in items {
                    objects.push(json!({
                        "Key": item["Key"],
                        "VersionId": item["VersionId"]
                    }));
                }
            }
        }

        let truncated = page["IsTruncated"].as_bool().unwrap_or(false);
        let next_key = page["NextKeyMarker"].as_str().unwrap_or("").to_string();
        let next_version = page["NextVersionIdMarker"]
            .as_str()
            .unwrap_or("")
            .to_string();

        if !objects.is_empty() {
            let request = json!({
                "Objects": objects,
                "Quiet": true
            });

            let file = std::env::temp_dir().join(format!("sss-delete-{}.json", std::process::id()));

            fs::write(&file, request.to_string()).map_err(|e| e.to_string())?;

            let file_arg = format!("file://{}", file.display());
            let mut c = cmd(
                "aws",
                &[
                    "s3api",
                    "delete-objects",
                    "--bucket",
                    bucket,
                    "--delete",
                    &file_arg,
                ],
            );
            c.env("AWS_PROFILE", PROFILE)
                .env("AWS_REGION", REGION)
                .env("AWS_DEFAULT_REGION", REGION);

            let result = run(c);
            let _ = fs::remove_file(file);
            result?;
        }

        if !truncated {
            break;
        }

        key_marker = next_key;
        version_marker = next_version;
    }

    Ok(())
}

fn destroy_all() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("Bad folder")?;

    let tf_dir = root.join("INFRA/terraform");
    let bootstrap_dir = tf_dir.join("bootstrap");

    let account = read({
        let mut c = cmd(
            "aws",
            &[
                "sts",
                "get-caller-identity",
                "--query",
                "Account",
                "--output",
                "text",
            ],
        );
        c.env("AWS_PROFILE", PROFILE);
        c
    })?;

    let bucket = format!("cloud-for-sss-tfstate-{account}");

    println!("WARNING: This will destroy the project's AWS infrastructure.");
    println!("AWS account: {account}");
    println!("Terraform state bucket: {bucket}");
    print!("Type DESTROY to continue: ");
    io::stdout().flush().ok();

    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|e| e.to_string())?;

    if answer.trim() != "DESTROY" {
        return Err("Cancelled. Nothing was changed.".into());
    }

    let profile = |mut c: Command| {
        c.env("AWS_PROFILE", PROFILE)
            .env("AWS_REGION", REGION)
            .env("AWS_DEFAULT_REGION", REGION);
        c
    };

    println!("\n1/5 Emptying project files bucket...");
    let files_bucket = format!("cloud-for-sss-{account}-files");
    empty_bucket(&files_bucket)?;

    println!("\n2/5 Destroying main infrastructure...");
    let mut main_destroy = cmd("terraform", &["destroy", "-input=false", "-auto-approve"]);
    main_destroy.current_dir(&tf_dir);
    run(profile(main_destroy))?;

    println!("\n3/5 Removing all versions from the state bucket...");
    empty_bucket(&bucket)?;

    println!("\n4/5 Initializing bootstrap Terraform...");
    let mut bootstrap_init = cmd("terraform", &["init", "-input=false"]);
    bootstrap_init.current_dir(&bootstrap_dir);
    run(profile(bootstrap_init))?;

    println!("\n5/5 Destroying the state bucket...");
    let mut bootstrap_destroy = cmd("terraform", &["destroy", "-input=false", "-auto-approve"]);
    bootstrap_destroy
        .current_dir(&bootstrap_dir)
        .env("TF_VAR_state_bucket", &bucket);
    run(profile(bootstrap_destroy))?;

    println!("\nProject infrastructure and Terraform state bucket destroyed.");
    Ok(())
}

fn main() {
    println!("1. Deploy");
    println!("2. Destroy everything");
    print!("Choose: ");
    io::stdout().flush().ok();

    let mut choice = String::new();
    if let Err(e) = io::stdin().read_line(&mut choice) {
        eprintln!("{e}");
        std::process::exit(1);
    }

    let result = match choice.trim() {
        "1" => deploy(),
        "2" => destroy_all(),
        _ => Err("Invalid choice.".into()),
    };

    if let Err(message) = result {
        eprintln!("\n{message}");
        std::process::exit(1);
    }
}
