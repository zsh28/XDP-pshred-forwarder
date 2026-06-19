use std::process::Command;

use anyhow::{Context as _, bail};
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
struct Opt {
    #[command(subcommand)]
    command: CommandOpt,
}

#[derive(Debug, Subcommand)]
enum CommandOpt {
    Build,
    Run {
        #[arg(last = true)]
        args: Vec<String>,
    },
}

fn main() -> anyhow::Result<()> {
    let opt = Opt::parse();

    match opt.command {
        CommandOpt::Build => run("cargo", &["build", "-p", "xdp-pshred-router"]),
        CommandOpt::Run { args } => {
            run("cargo", &["build", "-p", "xdp-pshred-router"])?;
            let mut cmd_args = vec![
                "run".to_string(),
                "-p".to_string(),
                "xdp-pshred-router".to_string(),
                "--".to_string(),
            ];
            cmd_args.extend(args);
            run_owned("cargo", &cmd_args)
        }
    }
}

fn run(program: &str, args: &[&str]) -> anyhow::Result<()> {
    let args = args
        .iter()
        .map(|arg| (*arg).to_string())
        .collect::<Vec<_>>();
    run_owned(program, &args)
}

fn run_owned(program: &str, args: &[String]) -> anyhow::Result<()> {
    let status = Command::new(program)
        .args(args)
        .status()
        .with_context(|| format!("failed to execute {program}"))?;

    if !status.success() {
        bail!("{program} failed with status {status}");
    }

    Ok(())
}
