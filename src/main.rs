use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use pierzu::debug::print_tree;
use pierzu::metrics::complexity::{cognitive_complexity, cyclomatic_complexity, max_nesting_depth};
use pierzu::metrics::functions::find_functions;
use pierzu::metrics::line::{LineCounts, count_code_lines, count_lines};
use pierzu::metrics::parameters::count_parameters;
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
    Functions { path: PathBuf },
}

struct FileSummary {
    path: PathBuf,
    lines: LineCounts,
    functions: usize,
}

struct FunctionRow {
    file: PathBuf,
    name: String,
    line: usize,
    code_lines: usize,
    params: usize,
    cyclomatic: usize,
    cognitive: usize,
    nesting: usize,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Analyze { path } => {
            if !path.exists() {
                bail!("path not found: {}", path.display());
            }

            let mut summaries = Vec::new();
            let mut skipped = 0;
            for file in find_source_files(&path) {
                match analyze(&file) {
                    Ok(summary) => summaries.push(summary),
                    Err(err) => {
                        eprintln!("warning {err:#}");
                        skipped += 1;
                    }
                }
            }
            print_summary(&summaries, skipped);
        }
        Command::Functions { path } => {
            if !path.exists() {
                bail!("path not found: {}", path.display());
            }

            let mut rows: Vec<FunctionRow> = Vec::new();
            for file in find_source_files(&path) {
                match function_rows(&file) {
                    Ok(file_rows) => rows.extend(file_rows),
                    Err(err) => {
                        eprintln!("warning {err:#}");
                    }
                }
            }
            rows.sort_by(|a, b| {
                b.cognitive
                    .cmp(&a.cognitive)
                    .then(b.cyclomatic.cmp(&a.cyclomatic))
            });
            print_functions(&rows);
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

fn print_summary(summaries: &[FileSummary], skipped: usize) {
    println!(
        "{:<30} {:>6} {:>6} {:>8} {:>6} {:>10}",
        "File", "Lines", "Code", "Comment", "Blank", "Functions"
    );
    for s in summaries {
        println!(
            "{:<30} {:>6} {:>6} {:>8} {:>6} {:>10}",
            s.path.display(),
            s.lines.total,
            s.lines.code,
            s.lines.comment,
            s.lines.blank,
            s.functions
        );
    }

    let total_lines: usize = summaries.iter().map(|x| x.lines.total).sum();
    let total_lines_code: usize = summaries.iter().map(|x| x.lines.code).sum();
    let total_lines_comment: usize = summaries.iter().map(|x| x.lines.comment).sum();
    let total_lines_blank: usize = summaries.iter().map(|x| x.lines.blank).sum();
    let total_functions: usize = summaries.iter().map(|x| x.functions).sum();

    println!(
        "{:<30} {:>6} {:>6} {:>8} {:>6} {:>10}",
        "Total",
        total_lines,
        total_lines_code,
        total_lines_comment,
        total_lines_blank,
        total_functions
    );

    println!("Total files {}. Skipped files: {skipped}", summaries.len());
}

fn print_functions(rows: &[FunctionRow]) {
    println!(
        "{:<16} {:<26} {:>9} {:>10} {:>7} {:>6} {:>5}",
        "Function", "Location", "Cognitive", "Cyclomatic", "Nesting", "Params", "Lines"
    );
    for s in rows {
        let location = format!("{}:{}", s.file.display(), s.line);
        println!(
            "{:<16} {:<26} {:>9} {:>10} {:>7} {:>6} {:>5}",
            s.name, location, s.cognitive, s.cyclomatic, s.nesting, s.params, s.code_lines
        );
    }
}

fn analyze(path: &Path) -> Result<FileSummary> {
    let source = read_source(path)?;
    let tree = parse_c(&source);
    let root = tree.root_node();
    let lines = count_lines(root, &source);
    let mut functions = Vec::new();
    find_functions(root, &source, &mut functions);
    Ok(FileSummary {
        path: path.to_path_buf(),
        lines,
        functions: functions.len(),
    })
}

fn function_rows(path: &Path) -> Result<Vec<FunctionRow>> {
    let source = read_source(path)?;
    let tree = parse_c(&source);
    let mut functions = Vec::new();
    find_functions(tree.root_node(), &source, &mut functions);

    let rows: Vec<FunctionRow> = functions
        .iter()
        .map(|f| FunctionRow {
            file: path.to_path_buf(),
            name: f.name.clone(),
            line: f.start_line,
            code_lines: count_code_lines(f.node),
            params: count_parameters(f.node, &source),
            cyclomatic: cyclomatic_complexity(f.node),
            cognitive: cognitive_complexity(f.node),
            nesting: max_nesting_depth(f.node),
        })
        .collect();

    Ok(rows)
}
