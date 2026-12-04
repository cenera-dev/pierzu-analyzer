//! Runs the `pierzu` program with a time limit and reads its JSON report.

use serde::Deserialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) const TIME_LIMIT: Duration = Duration::from_secs(60);

/// The parts of `pierzu check --format json` that the harness reads; a plain check has no `needs_human`.
#[derive(Deserialize)]
pub(crate) struct CheckReport {
    pub tool_version: String,
    pub findings: Vec<ReportedFinding>,
    #[serde(default)]
    pub needs_human: Vec<ReportedChange>,
    #[serde(default)]
    pub skipped: Vec<String>,
}

#[derive(Deserialize)]
pub(crate) struct ReportedFinding {
    pub metric: String,
    pub file: String,
    pub line: usize,
    pub unit: String,
    pub severity: String,
    pub message: String,
}

#[derive(Deserialize)]
pub(crate) struct ReportedChange {
    pub kind: String,
    pub file: String,
    pub line: usize,
    pub message: String,
}

pub(crate) fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The JSON report of `pierzu check` of `folder`; an error when pierzu fails or runs past `deadline`.
pub(crate) fn check_json(
    pierzu: &Path,
    folder: &Path,
    warnings: Stdio,
    deadline: Instant,
) -> Result<String, String> {
    let mut command = Command::new(pierzu);
    command
        .args(["check", "--format", "json", "--"])
        .arg(folder)
        .stderr(warnings);
    let (status, output) = output_before(command, deadline)?;
    if status.success() {
        Ok(output)
    } else {
        Err(format!("pierzu failed ({status})"))
    }
}

/// Runs `command` and gives its exit status and what it writes to its standard output; stops it at `deadline`.
pub(crate) fn output_before(
    mut command: Command,
    deadline: Instant,
) -> Result<(ExitStatus, String), String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| format!("no output from {program}"))?;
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
    Ok((status, output))
}

pub(crate) fn over_time_limit() -> String {
    format!("takes more than {} s", TIME_LIMIT.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_over_the_time_limit_is_stopped() {
        let this_test_program = std::env::current_exe().unwrap();
        let error = check_json(
            &this_test_program,
            Path::new("."),
            Stdio::null(),
            Instant::now(),
        )
        .unwrap_err();
        assert_eq!(error, "takes more than 60 s");
    }
}
