//! `pierzu baseline`: accept the current findings, so the ratchet fails only on new or worse ones.

use crate::analysis::{Analyzed, analyze};
use crate::print;
use pierzu_core::{BASELINE_PATH, Baseline};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(clap::Args)]
pub struct Args {
    /// A folder or a single file. Entries of files outside it are kept as they are.
    path: PathBuf,
    /// Only remove the entries whose findings are gone; never add one.
    #[arg(long)]
    prune: bool,
}

/// Writes `.pierzu/baseline.json` at the project root.
pub fn run(args: &Args) -> Result<(), String> {
    let analyzed = analyze(&args.path)?;
    if !analyzed.loaded.errors.is_empty() {
        return Err(format!(
            "the baseline is not written: {} files or folders could not be read, and their accepted findings would be lost",
            analyzed.loaded.errors.len()
        ));
    }
    let path = analyzed.project_root.join(BASELINE_PATH);
    let (baseline, summary) = if args.prune {
        let mut baseline = read(&path)?.ok_or_else(|| {
            format!(
                "{}: no baseline to prune; run `pierzu baseline` first",
                path.display()
            )
        })?;
        let removed = baseline.prune(&analyzed.findings, |entry| {
            analyzed.observes(&entry.metric, &entry.file)
        });
        (
            baseline,
            format!("removed {removed} fixed {}", entries(removed)),
        )
    } else {
        let mut baseline = new_baseline(&analyzed);
        let older = read(&path).map_err(|error| {
            format!("{error}; delete it to write a new baseline from the current findings only")
        })?;
        if let Some(older) = older {
            baseline
                .keep_entries_of(&older, |entry| {
                    !analyzed.observes(&entry.metric, &entry.file)
                })
                .map_err(|metric| {
                    format!(
                        "metric {metric} changed version; re-baseline at the project root (`pierzu baseline .`)"
                    )
                })?;
        }
        let count = baseline.entries.len();
        (baseline, format!("wrote {count} {}", entries(count)))
    };
    write(&path, &baseline)?;
    print(&format!("{summary} in {}\n", shown(&path).display()))
}

fn new_baseline(analyzed: &Analyzed) -> Baseline {
    Baseline::new(
        &analyzed.findings,
        analyzed.metric_versions.clone(),
        env!("CARGO_PKG_VERSION"),
        head_commit(&analyzed.project_root),
    )
}

/// `None` outside a git repository; inside one, a failure is worth a warning.
fn head_commit(project_root: &Path) -> Option<String> {
    if !project_root.join(".git").exists() {
        return None;
    }
    match pierzu_git::Repo::open(project_root).and_then(|repo| repo.commit("HEAD")) {
        Ok(commit) => Some(commit.id().to_owned()),
        // No commit yet.
        Err(pierzu_git::GitError::InvalidRevision { .. }) => None,
        Err(error) => {
            eprintln!("pierzu: warning: the baseline records no commit: {error}");
            None
        }
    }
}

/// `None` when there is no baseline file.
pub fn read(path: &Path) -> Result<Option<Baseline>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    Baseline::from_json(&text)
        .map(Some)
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Through a temporary file renamed over the old one, so an interrupted run never leaves half a baseline.
fn write(path: &Path, baseline: &Baseline) -> Result<(), String> {
    let cannot =
        |error: &dyn std::fmt::Display| format!("{}: cannot write: {error}", path.display());
    let json = baseline.to_json().map_err(|error| cannot(&error))?;
    let partial = path.with_extension("json.partial");
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| cannot(&error))?;
    }
    std::fs::write(&partial, json)
        .and_then(|()| std::fs::rename(&partial, path))
        .map_err(|error| match std::fs::remove_file(&partial) {
            Err(left) if left.kind() != ErrorKind::NotFound => format!(
                "{}; {} is left behind: {left}",
                cannot(&error),
                partial.display()
            ),
            _ => cannot(&error),
        })
}

/// Relative to the current folder when it is inside it.
fn shown(path: &Path) -> PathBuf {
    std::env::current_dir()
        .ok()
        .and_then(|here| path.strip_prefix(here).ok().map(Path::to_path_buf))
        .unwrap_or_else(|| path.to_path_buf())
}

fn entries(count: usize) -> &'static str {
    if count == 1 { "entry" } else { "entries" }
}
