# Architecture

## Design

- Serverless on AWS
- API behind API Gateway, APP served by CloudFront
- File saved on S3
- Infrastructure built using an automation tool
- Terraform deploys the whole stack (infrastructure, API code and website)
- Security for secrets
- CI/CD Actions
- Security and drift check
- Split repos for API/APP and INFRA
- One repo pulling APP and INFRA
- Bundle Script for logging in to AWS and deploying with Terraform

## Details

- Compute: AWS Lambda
- APP: HTML/CSS/JavaScript, private S3 bucket + CloudFront
- API: Python (plain Lambda handler), API Gateway HTTP API
- Database: DynamoDB
- Automation Tool: Terraform
- Repo Tokens: fine-grained, expire after 90 days
- CI/CD Actions: GitHub Actions
- Security/Drift: Checkov + `terraform plan`, daily
- Split Repos/Main Repo: Submodules, synced automatically on push
- Bundle Script: Rust (cause why not)
- Private S3 buckets, public webserver and API
- AWS Free Tier where possible

## File Structure

- Cloud-for-SSS-Project
	- Github workflows
	- APP (submodule)
		- Github workflows
		- API 
      - Lambda Hangler in Python
		- APP
			- HTML/CSS/JS
	- INFRA (submodule)
		- Github workflows
		- Terraform
	- Bundle
		- Rust

## Building Philosophy

- Clone the repository
- Compile the rust script
- Run it: it opens the AWS login in the browser and deploys everything with Terraform
- Deployed!
