use std::env;
use std::io::{self, Write};
use std::process::{exit, Command};

fn run(program: &str, args: &[&str]) -> bool {
    println!("\nRunning: {} {}", program, args.join(" "));

    match Command::new(program).args(args).status() {
        Ok(status) => status.success(),
        Err(error) => {
            eprintln!("Could not execute {}: {}", program, error);
            false
        }
    }
}

fn ask(question: &str) -> String {
    print!("{}", question);
    io::stdout().flush().unwrap();

    let mut value = String::new();
    io::stdin().read_line(&mut value).unwrap();

    value.trim().to_string()
}

fn main() {
    let args: Vec<String> = env::args().collect();

    let destroy = args.iter().any(|arg| arg == "--destroy");

    println!("Cloud SSS deployment");
    println!("AWS region: eu-north-1");

    let profile = ask("AWS CLI profile name: ");

    if !run("aws", &["sso", "login", "--profile", &profile]) {
        eprintln!("AWS login failed.");
        exit(1);
    }

    let mut terraform = Command::new("terraform");

    terraform
        .current_dir("INFRA/terraform")
        .env("AWS_PROFILE", &profile)
        .env("AWS_DEFAULT_REGION", "eu-north-1");

    if destroy {
        println!("\nWARNING: This will destroy your AWS resources.");

        let confirmation = ask("Type DESTROY to continue: ");

        if confirmation != "DESTROY" {
            println!("Cancelled.");
            return;
        }

        let status = terraform
            .arg("destroy")
            .arg("-auto-approve")
            .status()
            .expect("Terraform destroy failed");

        if !status.success() {
            exit(1);
        }

        println!("Infrastructure destroyed.");
        return;
    }

    let admin_cidr = ask("Your public IP address with /32 (example 1.2.3.4/32): ");
    let repository_url = ask("Public Git repository HTTPS URL: ");

    let tfvars = format!(
        "admin_cidr = \"{}\"\nrepository_url = \"{}\"\n",
        admin_cidr, repository_url
    );

    std::fs::write("INFRA/terraform/terraform.tfvars", tfvars)
        .expect("Could not write Terraform variables");

    if !run("terraform", &["-version"]) {
        exit(1);
    }

    let init = Command::new("terraform")
        .current_dir("INFRA/terraform")
        .env("AWS_PROFILE", &profile)
        .env("AWS_DEFAULT_REGION", "eu-north-1")
        .arg("init")
        .status()
        .expect("Terraform init failed");

    if !init.success() {
        exit(1);
    }

    let plan = Command::new("terraform")
        .current_dir("INFRA/terraform")
        .env("AWS_PROFILE", &profile)
        .env("AWS_DEFAULT_REGION", "eu-north-1")
        .arg("plan")
        .status()
        .expect("Terraform plan failed");

    if !plan.success() {
        exit(1);
    }

    println!("\nReview the plan and your AWS budget before continuing.");

    if ask("Type DEPLOY to create the resources: ") != "DEPLOY" {
        println!("Deployment cancelled.");
        return;
    }

    let apply = Command::new("terraform")
        .current_dir("INFRA/terraform")
        .env("AWS_PROFILE", &profile)
        .env("AWS_DEFAULT_REGION", "eu-north-1")
        .arg("apply")
        .arg("-auto-approve")
        .status()
        .expect("Terraform apply failed");

    if !apply.success() {
        exit(1);
    }

    let output = Command::new("terraform")
        .current_dir("INFRA/terraform")
        .env("AWS_PROFILE", &profile)
        .env("AWS_DEFAULT_REGION", "eu-north-1")
        .arg("output")
        .arg("application_url")
        .output()
        .expect("Could not get application URL");

    println!(
        "\nApplication URL: {}",
        String::from_utf8_lossy(&output.stdout)
    );

    println!("Deployment initiated.");
    println!("EC2 may need several minutes to finish installing software.");
}
