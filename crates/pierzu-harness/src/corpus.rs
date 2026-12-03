//! `pierzu-harness corpus <folder>...`: what Pierzu measures and finds in real projects, one row per project.

use pierzu_config::Config;
use pierzu_core::BUILT_IN_METRICS;
use pierzu_metrics::Coverage;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const RUNS: usize = 3;
const TIME_LIMIT: Duration = Duration::from_secs(60);
const SOURCE_FILE: &str = "corpus-source.txt";

/// The part of `pierzu check --format json` that the table shows.
#[derive(Deserialize)]
struct Report {
    tool_version: String,
    findings: Vec<ReportedFinding>,
    skipped: Vec<String>,
}

#[derive(Deserialize)]
struct ReportedFinding {
    metric: String,
}

struct Project {
    name: String,
    source: String,
    tool_version: String,
    files: usize,
    coverage: Coverage,
    findings: BTreeMap<String, usize>,
    switched_off: BTreeSet<&'static str>,
    skipped: Vec<String>,
    time: Duration,
}

pub struct Corpus {
    pub table: String,
    pub failures: Vec<String>,
}

/// Runs the program `pierzu` on each of `folders`, which must be the roots of their projects.
pub fn run(pierzu: &Path, folders: &[PathBuf]) -> Corpus {
    let mut projects = Vec::new();
    let mut failures = Vec::new();
    for folder in folders {
        match Project::measure(pierzu, folder, Instant::now() + TIME_LIMIT) {
            Ok(project) => projects.push(project),
            Err(error) => failures.push(format!("{}: {error}", folder.display())),
        }
    }
    Corpus {
        table: table(&projects),
        failures,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    Debug,
    Release,
}

/// Builds the `pierzu` program and gives its path, so the table never comes from an old build.
pub fn build_pierzu(build: Build) -> Result<PathBuf, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .args(["build", "--quiet", "--package", "pierzu-cli"])
        .args(["--message-format", "json-render-diagnostics"])
        .arg("--locked")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .stderr(Stdio::inherit());
    if build == Build::Release {
        command.arg("--release");
    }
    let output = command
        .output()
        .map_err(|error| format!("cannot run cargo: {error}"))?;
    if !output.status.success() {
        return Err("cannot build pierzu".to_owned());
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<BuildMessage>(line).ok())
        .filter_map(|message| message.executable)
        .next_back()
        .ok_or_else(|| "cargo did not say where pierzu is".to_owned())
}

/// The part of a line of `cargo build --message-format json` that names a built program.
#[derive(Deserialize)]
struct BuildMessage {
    executable: Option<PathBuf>,
}

impl Project {
    fn measure(pierzu: &Path, folder: &Path, deadline: Instant) -> Result<Self, String> {
        require_project_root(folder)?;
        let (report, time) = timed_report(pierzu, folder, deadline)?;
        let config = Config::load(folder, &pierzu_metrics::all())?;
        let loaded = pierzu_lang::load(
            folder,
            &config.ignore,
            &config.parsing.for_project(folder, &config.ignore),
        )
        .map_err(|error| error.to_string())?;
        let coverage = loaded.files.iter().map(Coverage::of).sum();
        if Instant::now() >= deadline {
            return Err(over_time_limit());
        }
        let registry = config.registry(pierzu_metrics::all());
        let switched_off = metric_ids()
            .filter(|id| registry.config(id).is_none())
            .collect();
        let mut findings = BTreeMap::new();
        for finding in report.findings {
            *findings.entry(finding.metric).or_default() += 1;
        }
        Ok(Self {
            name: folder_name(folder),
            source: source_commit(folder)?,
            tool_version: report.tool_version,
            files: loaded.files.len(),
            coverage,
            findings,
            switched_off,
            skipped: report.skipped,
            time,
        })
    }

    fn cells(&self, metrics: &BTreeSet<&str>) -> Vec<String> {
        let coverage = &self.coverage;
        let mut cells = vec![
            self.name.clone(),
            self.source.replace('|', "\\|"),
            self.files.to_string(),
            coverage.lines.to_string(),
            percent(coverage.measured_lines, coverage.lines),
            format!("{}/{}", coverage.measured_functions, coverage.functions),
            format!("{:.2} s", self.time.as_secs_f64()),
        ];
        cells.extend(metrics.iter().map(|&metric| {
            if self.switched_off.contains(metric) {
                return "off".to_owned();
            }
            self.findings.get(metric).copied().unwrap_or(0).to_string()
        }));
        cells
    }
}

fn metric_ids() -> impl Iterator<Item = &'static str> {
    pierzu_metrics::all().into_iter().map(|metric| metric.id())
}

/// In a folder below a project's root, `check` would use the configuration of that project.
fn require_project_root(folder: &Path) -> Result<(), String> {
    let real = |path: &Path| path.canonicalize().map_err(|error| error.to_string());
    let root = pierzu_lang::project_root(folder);
    if real(folder)? == real(&root)? {
        Ok(())
    } else {
        Err(format!(
            "not the root of its project, which is {}; add a `.git` folder to a copy",
            root.display()
        ))
    }
}

fn folder_name(folder: &Path) -> String {
    let real = folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf());
    real.file_name()
        .unwrap_or(folder.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// The first line of the file that says where a copy comes from.
fn source_commit(folder: &Path) -> Result<String, String> {
    let path = folder.join(SOURCE_FILE);
    let exists = path.try_exists().map_err(|error| error.to_string())?;
    if !exists {
        return Ok("-".to_owned());
    }
    let text = pierzu_lang::read_source(&path).map_err(|error| error.to_string())?;
    let commit = text.lines().next().unwrap_or_default();
    Ok(commit.trim().to_owned())
}

/// The report of `pierzu check` and the median of its run times.
fn timed_report(
    pierzu: &Path,
    folder: &Path,
    deadline: Instant,
) -> Result<(Report, Duration), String> {
    let mut times = Vec::with_capacity(RUNS);
    let mut json = String::new();
    for run in 0..RUNS {
        let start = Instant::now();
        let warnings = if run == 0 {
            Stdio::inherit()
        } else {
            Stdio::null()
        };
        json = check(pierzu, folder, warnings, deadline)?;
        times.push(start.elapsed());
    }
    times.sort_unstable();
    let report = serde_json::from_str(&json)
        .map_err(|error| format!("cannot read the JSON report: {error}"))?;
    Ok((report, times[RUNS / 2]))
}

fn check(
    pierzu: &Path,
    folder: &Path,
    warnings: Stdio,
    deadline: Instant,
) -> Result<String, String> {
    let mut child = Command::new(pierzu)
        .args(["check", "--format", "json", "--"])
        .arg(folder)
        .stdout(Stdio::piped())
        .stderr(warnings)
        .spawn()
        .map_err(|error| format!("cannot run {}: {error}", pierzu.display()))?;
    let mut stdout = child.stdout.take().ok_or("no output from pierzu")?;
    let reader = thread::spawn(move || {
        let mut text = String::new();
        stdout.read_to_string(&mut text).map(|_| text)
    });
    let status = loop {
        if Instant::now() >= deadline {
            child.kill().map_err(|error| error.to_string())?;
            child.wait().map_err(|error| error.to_string())?;
            return Err(over_time_limit());
        }
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            break status;
        }
        thread::sleep(Duration::from_millis(2));
    };
    let output = reader
        .join()
        .map_err(|_| "reading the report failed".to_owned())?
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(output)
    } else {
        Err(format!("pierzu failed ({status})"))
    }
}

fn over_time_limit() -> String {
    format!("takes more than {} s", TIME_LIMIT.as_secs())
}

fn table(projects: &[Project]) -> String {
    let reported = projects
        .iter()
        .flat_map(|project| project.findings.keys().map(String::as_str));
    let mut metrics: BTreeSet<&str> = metric_ids().chain(BUILT_IN_METRICS).collect();
    metrics.extend(reported);
    let mut header = vec![
        "project",
        "source",
        "files",
        "code lines",
        "lines measured",
        "functions measured",
        "time",
    ];
    header.extend(&metrics);
    let mut text = String::new();
    if let Some(project) = projects.first() {
        let _ = writeln!(text, "Pierzu {}\n", project.tool_version);
    }
    let _ = writeln!(text, "| {} |", header.join(" | "));
    let _ = writeln!(text, "|{}", "---|".repeat(header.len()));
    for project in projects {
        let _ = writeln!(text, "| {} |", project.cells(&metrics).join(" | "));
    }
    for project in projects {
        for skipped in &project.skipped {
            let _ = writeln!(text, "\nnot loaded, {}: {skipped}", project.name);
        }
    }
    text
}

/// Rounded down, so that only full coverage shows 100.00%.
fn percent(part: usize, whole: usize) -> String {
    let hundredths = (part * 10_000).checked_div(whole).unwrap_or(10_000);
    format!("{}.{:02}%", hundredths / 100, hundredths % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_are_rounded_down() {
        assert_eq!(percent(1, 3), "33.33%");
        assert_eq!(percent(99_999, 100_000), "99.99%");
        assert_eq!(percent(5, 5), "100.00%");
        assert_eq!(percent(0, 0), "100.00%");
    }

    #[test]
    fn a_run_over_the_time_limit_is_stopped() {
        let this_test_program = std::env::current_exe().unwrap();
        let error = check(
            &this_test_program,
            Path::new("."),
            Stdio::null(),
            Instant::now(),
        )
        .unwrap_err();
        assert_eq!(error, "takes more than 60 s");
    }
}
