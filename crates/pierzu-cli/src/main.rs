//! Command-line interface: commands, pierzu.toml and exit codes.

mod check;
mod config;

use clap::{Parser, Subcommand};
use std::process::ExitCode;

/// Exit code for a tool error (bad arguments, a path that can't be analyzed). Clap uses it for usage errors too.
const TOOL_ERROR: u8 = 2;

#[derive(Parser)]
#[command(
    name = "pierzu",
    version,
    about = "Code-health analyzer for Rust and C++"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Analyze the files under a path and print the findings.
    Check(check::Args),
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Check(args) => check::run(&args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pierzu: {error}");
            ExitCode::from(TOOL_ERROR)
        }
    }
}
