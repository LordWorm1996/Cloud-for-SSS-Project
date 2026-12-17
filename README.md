# Cloud-for-SSS-Project

APP and API for AWS

## Requirements

- `aws-cli-v2`
- `rust`
- `terraform`

## How to Deploy
```bash 
git clone --recurse-submodules https://github.com/LordWorm1996/Cloud-for-SSS-Project.git
cd Cloud-for-SSS-Project/init_script
cargo run
```
- Choose option 1 to install
- You MUST have a browser if you don't run `aws login --remote` and proceed with it and re-run

## Website

![Example image](./img/example.png)

## Diagram of Infrastructure

![Example image](./img/diagram.png)

## Troubleshooting

- Any command not found message should point to the fact that you might not have one of the three packages installed
- Keep in mind those package names are Arch Linux specific, if your distribution doesn't use the pacman package manager the package name might defer
- For Windows and MAC install those packages in the OS's specific way
- If you think that you have encountered a bug feel free to open an issue or submit a fix with a pull request

## How to Destroy the Deployment

- When you run the script to deploy it choose option 2 to destroy the installation
