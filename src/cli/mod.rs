mod commands;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// Code health and architecture analyzer for C and Rust.
#[derive(Parser)]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Line counts, findings and health score for a file or folder
    Analyze {
        /// File or folder to analyze (respects .gitignore)
        path: PathBuf,
    },
    /// Print the tree-sitter syntax tree of one file
    PrintTree {
        /// Source file to parse
        path: PathBuf,
    },
    /// Per-function metrics for a file or folder, most complex first
    Functions {
        /// File or folder to analyze (respects .gitignore)
        path: PathBuf,
    },
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Analyze { path } => commands::analyze(&path),
        Command::Functions { path } => commands::functions(&path),
        Command::PrintTree { path } => commands::show_tree(&path),
    }
}
