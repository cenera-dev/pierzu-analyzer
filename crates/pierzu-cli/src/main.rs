//! Command-line interface: commands and exit codes.

mod analysis;
mod changed_since;
mod check;
mod left_out;
mod marks;
mod no_longer_analyzed;
mod paths_on_disk;
mod weakened_tests;

use check::Outcome;
use clap::{Parser, Subcommand};
use std::io::{ErrorKind, Write};
use std::process::ExitCode;

/// The health is below the minimum, or the change has something new or worse.
const CHECK_FAILED: u8 = 1;
/// The change has something that a person has to look at (also when something is new or worse).
const NEEDS_HUMAN: u8 = 3;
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
    /// Analyze the files under a path and print the findings.
    Check(check::Args),
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Check(args) => check::run(&args),
    };
    match result {
        Ok(Outcome::Passed) => ExitCode::SUCCESS,
        Ok(Outcome::Failed) => ExitCode::from(CHECK_FAILED),
        Ok(Outcome::NeedsHuman) => ExitCode::from(NEEDS_HUMAN),
        Err(error) => {
            tell(&error);
            ExitCode::from(TOOL_ERROR)
        }
    }
}

/// Writes a line on stderr. A reader that closed it must not change the exit code, as `eprintln!` would.
fn tell(message: &str) {
    let _ = writeln!(std::io::stderr(), "pierzu: {message}");
}

/// Writes `report` on stdout: a text report through the colour filter, which removes its colour where `colour` or the
/// terminal says so, and a report for tools byte for byte. A reader that stops early (`pierzu check . | head`) is not a
/// failure.
fn print(report: &str, colour: Option<anstream::ColorChoice>) -> Result<(), String> {
    let stdout = std::io::stdout().lock();
    let written = match colour {
        Some(colour) => write_all(anstream::AutoStream::new(stdout, colour), report),
        None => write_all(stdout, report),
    };
    match written {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => {
            Err(format!("cannot write the report: {error}"))
        }
        _ => Ok(()),
    }
}

fn write_all(mut out: impl Write, report: &str) -> std::io::Result<()> {
    out.write_all(report.as_bytes())?;
    out.flush()
}
