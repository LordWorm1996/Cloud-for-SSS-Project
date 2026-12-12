# Architecture
## Design
- Hosted on EC2 Instance
- API/APP with a webserver interface
- File saved on S3
- Infrastructure built using an automation tool
- Security for secrets
- CI/CD Actions
- Split repos for API and APP
- One repo pulling API and APP
- Bundle Script for initializing AWS CLI, creating `.env`...
## Details
- EC2 Instances: Debian Linux
- APP: HTML/CSS/JavaScript
- API: Python
- Database: MongoDB
- Automation Tool: Terraform
- Secret Security: `.env` on `.gitignore`
- CI/CD Actions: GitHub Actions
- Split Repos/Main Repo: Submodules
- Bundle Script: Rust (cause why not)
- Private Network for the database, public for the webserver
- Free Tier on AWS on everything 
## File Structure
- Cloud-for-SSS-Project
	- APP
		- API
			- Python 
		- APP
			- HTML/CSS/JS
	- INFRA
		- Terraform
	- Bundle -> Not Yet
		- Rust -> Not Yet
## Building Philosophy
- Clone the repository
- Compile the rust script
- Run and complete the asked steps
- Deployed!
