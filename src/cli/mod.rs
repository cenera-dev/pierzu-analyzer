mod commands;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    Analyze { path: PathBuf },
    PrintTree { path: PathBuf },
    Functions { path: PathBuf },
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Analyze { path } => commands::analyze(&path),
        Command::Functions { path } => commands::functions(&path),
        Command::PrintTree { path } => commands::show_tree(&path),
    }
}
