use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use pierzu::debug::print_tree;
use pierzu::metrics::counting::{count_bool_ops, count_kind};
use pierzu::metrics::functions::{find_functions, function_names_query};
use pierzu::metrics::line::count_lines;
use pierzu::parse::parse_c;
use pierzu::walk::find_source_files;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Analyze { path: PathBuf },
    PrintTree { path: PathBuf },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Analyze { path } => {
            if !path.exists() {
                bail!("path not found: {}", path.display());
            }

            for file in find_source_files(&path) {
                println!("==>{}", file.display());
                if let Err(err) = analyze(&file) {
                    eprintln!("warning {err:#}");
                }
            }
        }
        Command::PrintTree { path } => show_tree(&path)?,
    }
    Ok(())
}

fn read_source(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))
}

fn show_tree(path: &Path) -> Result<()> {
    let source = read_source(path)?;
    let tree = parse_c(&source);
    let root = tree.root_node();
    print_tree(root, None, &source, 0);
    Ok(())
}

fn analyze(path: &Path) -> Result<()> {
    let source = read_source(path)?;
    let tree = parse_c(&source);
    let root = tree.root_node();

    println!("tree: {:?}", count_lines(root, &source));

    let mut functions = Vec::new();
    find_functions(root, &source, &mut functions);

    for function in &functions {
        println!(
            "function definition: {} (lines: {}-{})",
            function.name, function.start_line, function.end_line
        );
    }
    println!("bool operators: {}", count_bool_ops(tree.root_node()));
    println!(
        "if_statements: {}",
        count_kind(tree.root_node(), "if_statement")
    );

    println!(
        "query: {:?}",
        function_names_query(tree.root_node(), &source)
    );
    Ok(())
}
