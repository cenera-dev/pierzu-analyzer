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
