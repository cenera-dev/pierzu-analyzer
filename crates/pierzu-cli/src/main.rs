//! Command-line interface: commands, pierzu.toml and exit codes.

mod analysis;
mod baseline;
mod check;
mod config;

use clap::{Parser, Subcommand};
use std::io::{ErrorKind, Write};
use std::process::ExitCode;

/// Exit code when the findings are new or worse than the baseline's.
const RATCHET_FAILED: u8 = 1;
/// Exit code for a tool error (bad arguments, a path that can't be analyzed). Clap uses it for
/// usage errors too.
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
    /// Analyze the files under a path, print the findings and compare them with the baseline (experimental).
    Check(check::Args),
    /// Experimental, not for gating CI: write `.pierzu/baseline.json`, the findings the ratchet accepts.
    Baseline(baseline::Args),
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Check(args) => check::run(&args),
        Command::Baseline(args) => baseline::run(&args).map(|()| true),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(RATCHET_FAILED),
        Err(error) => {
            eprintln!("pierzu: {error}");
            ExitCode::from(TOOL_ERROR)
        }
    }
}

/// Writes `report` on stdout. A reader that stops early (`pierzu check . | head`) is not a failure.
fn print(report: &str) -> Result<(), String> {
    match std::io::stdout().lock().write_all(report.as_bytes()) {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => {
            Err(format!("cannot write the report: {error}"))
        }
        _ => Ok(()),
    }
}
