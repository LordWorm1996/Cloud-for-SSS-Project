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
    match c.status() {
        Ok(s) if s.success() => Ok(()),
        _ => Err(format!("This step failed: {c:?}")),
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

fn installed(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn deploy() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("Bad folder")?;
    let tf_dir = root.join("INFRA/terraform");
    let app = root.join("APP");
    if !tf_dir.join("main.tf").exists() || !app.join("API/app.py").exists() {
        return Err("APP or INFRA is empty. Run: git submodule update --init".into());
    }

    let python = ["python3", "python"].into_iter().find(|p| installed(p));
    let missing: Vec<&str> = [
        ("AWS CLI", installed("aws")),
        ("Terraform", installed("terraform")),
        ("Python", python.is_some()),
    ]
    .iter()
    .filter(|(_, ok)| !ok)
    .map(|(name, _)| *name)
    .collect();
    if !missing.is_empty() {
        return Err(format!("Please install: {}", missing.join(", ")));
    }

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

    let terraform = |args: &[&str]| {
        let mut c = cmd("terraform", args);
        c.current_dir(&tf_dir)
            .env("AWS_PROFILE", PROFILE)
            .env("TF_VAR_region", REGION)
            .env("TF_VAR_app_path", &app)
            .env("TF_VAR_python", python.unwrap());
        c
    };
    println!("Deploying (this can take 10 minutes)...");
    run(terraform(&["init", "-input=false"]))?;
    run(terraform(&["apply", "-input=false", "-auto-approve"]))?;
    println!(
        "\nDeployed! Open {}",
        read(terraform(&["output", "-raw", "frontend_url"]))?
    );
    Ok(())
}

fn main() {
    if let Err(message) = deploy() {
        eprintln!("\n{message}\n\nFix the problem above and run it again.");
        std::process::exit(1);
    }
}
