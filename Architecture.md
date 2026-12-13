# Architecture
## Design
- Serverless on AWS
- API behind API Gateway, APP served by CloudFront
- File saved on S3
- Infrastructure built using an automation tool
- Security for secrets
- CI/CD Actions
- Security and drift check
- Split repos for API/APP and INFRA
- One repo pulling APP and INFRA
- Bundle Script for initializing AWS CLI, creating `.env`... -> Not Yet
## Details
- Compute: AWS Lambda
- APP: HTML/CSS/JavaScript, private S3 bucket + CloudFront
- API: Python (Flask + apig-wsgi), API Gateway HTTP API
- Database: DynamoDB
- Automation Tool: Terraform
- Secret Security: GitHub Secrets, OIDC login to AWS, `.env` on `.gitignore`
- Repo Tokens: fine-grained, expire after 90 days
- CI/CD Actions: GitHub Actions
- Security/Drift: Checkov + `terraform plan`, daily
- Split Repos/Main Repo: Submodules, synced automatically on push
- Bundle Script: Rust (cause why not) -> Not Yet
- Private S3 buckets, public webserver and API (no authentication)
- AWS Free Tier where possible
## File Structure
- Cloud-for-SSS-Project
	- .github
		- workflows
			- sync.yml
	- APP (submodule)
		- .github
			- workflows
		- API
			- Python
		- APP
			- HTML/CSS/JS
	- INFRA (submodule)
		- .github
			- workflows
		- terraform
			- Terraform
	- Bundle -> Not Yet
		- Rust -> Not Yet
## Building Philosophy
- Clone the repository
- Compile the rust script -> Not Yet
- Run and complete the asked steps -> Not Yet
- Deployed!
