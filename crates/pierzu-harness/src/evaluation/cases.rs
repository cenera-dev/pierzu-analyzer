//! Planted cases: a small repository with a base commit and a change, and the places where a check must report.

use super::{at, read_json};
use crate::corpus::folder_name;
use crate::pierzu_run::{CheckReport, TIME_LIMIT, output_before};
use pierzu_core::Severity;
use serde::Deserialize;
use std::ffi::OsStr;
use std::fmt;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

/// `expected.json` of a case.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseFile {
    check: String,
    description: String,
    #[serde(default)]
    deleted: Vec<String>,
    /// Other checks that the documentation of `check` names as reporting the defect instead of it.
    #[serde(default)]
    also_caught_by: Vec<String>,
    expected: Vec<ExpectedPlace>,
}

/// Where the check must report: a file, and the lines of the planted code when the check names a line.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedPlace {
    pub file: String,
    pub first_line: Option<usize>,
    pub last_line: Option<usize>,
}

impl ExpectedPlace {
    fn lines(&self) -> (usize, usize) {
        (
            self.first_line.unwrap_or(0),
            self.last_line.unwrap_or(usize::MAX),
        )
    }

    fn matches(&self, reported: &Reported) -> bool {
        let (first, last) = self.lines();
        self.file == reported.file && (first..=last).contains(&reported.line)
    }

    fn width(&self) -> usize {
        let (first, last) = self.lines();
        last.saturating_sub(first)
    }
}

impl fmt::Display for ExpectedPlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file)?;
        if self.first_line.is_none() && self.last_line.is_none() {
            return Ok(());
        }
        let line = |line: Option<usize>| line.map(|line| line.to_string()).unwrap_or_default();
        write!(f, ":{}-{}", line(self.first_line), line(self.last_line))
    }
}

/// How much a report weighs at the gate: a finding by its severity; a change for a person fails like an Error and
/// weighs the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    Finding(Severity),
    NeedsHuman,
}

impl Weight {
    pub fn as_str(self) -> &'static str {
        match self {
            Weight::Finding(severity) => severity.as_str(),
            Weight::NeedsHuman => "needs a human",
        }
    }
}

/// A finding or a change for a person, as the gate reports it. `check` is the metric or the kind.
#[derive(Debug, Clone)]
pub struct Reported {
    pub check: String,
    pub file: String,
    pub line: usize,
    pub weight: Weight,
    pub message: String,
}

#[derive(Debug)]
pub struct CaseOutcome {
    pub check: String,
    pub name: String,
    pub description: String,
    pub missed: Vec<ExpectedPlace>,
    pub caught_by_check: usize,
    /// Planted defects that one of the case's other checks reported instead.
    pub caught_by_others: usize,
    /// What the check reported beyond the expected places.
    pub extra: Vec<Reported>,
    pub heaviest: Option<Weight>,
}

impl CaseOutcome {
    pub fn is_negative(&self) -> bool {
        self.planted() == 0
    }

    pub fn planted(&self) -> usize {
        self.caught_by_check + self.caught_by_others + self.missed.len()
    }
}

fn reported(report: CheckReport) -> Result<Vec<Reported>, String> {
    let mut all = Vec::new();
    for finding in report.findings {
        let severity = Severity::from_name(&finding.severity)
            .ok_or_else(|| format!("unknown severity {}", finding.severity))?;
        all.push(Reported {
            check: finding.metric,
            file: finding.file,
            line: finding.line,
            weight: Weight::Finding(severity),
            message: finding.message,
        });
    }
    all.extend(report.needs_human.into_iter().map(|change| Reported {
        check: change.kind,
        file: change.file,
        line: change.line,
        weight: Weight::NeedsHuman,
        message: change.message,
    }));
    Ok(all)
}

/// The case folders below `cases`: `cases/<check>/<case>/`, sorted.
pub fn case_folders(cases: &Path) -> Result<Vec<PathBuf>, String> {
    let mut folders = Vec::new();
    for check in sorted_folders(cases)? {
        folders.extend(sorted_folders(&check)?);
    }
    Ok(folders)
}

fn sorted_folders(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(folder).map_err(|error| at(folder, &error))?;
    let mut folders = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| at(folder, &error))?;
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            folders.push(entry.path());
        }
    }
    folders.sort();
    Ok(folders)
}

/// Builds the repository of the case in the empty folder `work`, runs the gate on it and compares what it reports.
pub fn evaluate(pierzu: &Path, case: &Path, work: &Path) -> Result<CaseOutcome, String> {
    let file: CaseFile = read_json(&case.join("expected.json"))?;
    let name = folder_name(case);
    let repository = work
        .join(folder_name(case.parent().unwrap_or(case)))
        .join(&name);
    build_repository(case, &file.deleted, &repository)?;
    let reported = gate(pierzu, &repository)?;
    Ok(compare(file, name, reported))
}

fn compare(file: CaseFile, name: String, reported: Vec<Reported>) -> CaseOutcome {
    let (own, others): (Vec<Reported>, Vec<Reported>) = reported
        .into_iter()
        .filter(|item| item.check == file.check || file.also_caught_by.contains(&item.check))
        .partition(|item| item.check == file.check);
    let heaviest = own.iter().map(|item| item.weight).max();
    let mut missed = file.expected;
    let planted = missed.len();
    let mut extra = Vec::new();
    for item in own {
        match narrowest_match(&missed, &item) {
            Some(index) => {
                missed.remove(index);
            }
            None => extra.push(item),
        }
    }
    let caught_by_check = planted - missed.len();
    let before_others = missed.len();
    for item in &others {
        if let Some(index) = narrowest_match(&missed, item) {
            missed.remove(index);
        }
    }
    CaseOutcome {
        check: file.check,
        name,
        description: file.description,
        caught_by_others: before_others - missed.len(),
        missed,
        caught_by_check,
        extra,
        heaviest,
    }
}

/// The index of the narrowest place that `item` matches, so that a wide place does not take a report that only a narrow
/// one can match.
fn narrowest_match(places: &[ExpectedPlace], item: &Reported) -> Option<usize> {
    places
        .iter()
        .enumerate()
        .filter(|(_, place)| place.matches(item))
        .min_by_key(|(_, place)| place.width())
        .map(|(index, _)| index)
}

/// A repository whose one commit holds `base/`, with `change/` written over it and `deleted` removed.
fn build_repository(case: &Path, deleted: &[String], repository: &Path) -> Result<(), String> {
    std::fs::create_dir_all(repository).map_err(|error| at(repository, &error))?;
    copy_tree(&case.join("base"), repository)?;
    git(repository, &["init", "--quiet", "--initial-branch=main"])?;
    git(repository, &["add", "--all"])?;
    git(
        repository,
        &["commit", "--quiet", "--allow-empty", "-m", "base"],
    )?;
    copy_tree(&case.join("change"), repository)?;
    for path in deleted {
        let file = repository.join(path);
        std::fs::remove_file(&file).map_err(|error| at(&file, &error))?;
    }
    Ok(())
}

/// Copies the files below `from` into `to`; a missing `from` copies nothing.
fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    let entries = match std::fs::read_dir(from) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(at(from, &error)),
    };
    for entry in entries {
        let entry = entry.map_err(|error| at(from, &error))?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            std::fs::create_dir_all(&target).map_err(|error| at(&target, &error))?;
            copy_tree(&source, &target)?;
        } else {
            std::fs::copy(&source, &target).map_err(|error| at(&target, &error))?;
        }
    }
    Ok(())
}

fn git(repository: &Path, args: &[&str]) -> Result<(), String> {
    let mut command = isolated("git", repository);
    command.args([
        "-c",
        "user.name=Evaluation",
        "-c",
        "user.email=evaluation@example.com",
        "-c",
        "commit.gpgsign=false",
        "-c",
        "core.autocrlf=false",
    ]);
    let status = command
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(at(repository, &format!("git {} failed", args.join(" "))))
    }
}

/// A command in `folder` that ignores the Git settings of the machine and of a calling hook.
fn isolated(program: impl AsRef<OsStr>, folder: &Path) -> Command {
    let mut command = Command::new(program);
    for (variable, _) in std::env::vars_os() {
        if variable.to_string_lossy().starts_with("GIT_") {
            command.env_remove(variable);
        }
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .current_dir(folder);
    command
}

/// Pierzu's exit code when it could not do the comparison; the others say what the gate found.
const GATE_ERROR: i32 = 2;

fn gate(pierzu: &Path, repository: &Path) -> Result<Vec<Reported>, String> {
    let mut command = isolated(pierzu, repository);
    let arguments = [
        "check",
        "--changed-since",
        "HEAD",
        "--format",
        "json",
        "--",
        ".",
    ];
    command.args(arguments).stderr(Stdio::null());
    let (status, output) = output_before(command, Instant::now() + TIME_LIMIT)
        .map_err(|error| at(repository, &error))?;
    if status.code().is_none_or(|code| code == GATE_ERROR) {
        return Err(at(repository, &format!("pierzu failed ({status})")));
    }
    let report: CheckReport =
        serde_json::from_str(&output).map_err(|error| at(repository, &error))?;
    reported(report).map_err(|error| at(repository, &error))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(first: usize, last: usize) -> ExpectedPlace {
        ExpectedPlace {
            file: "src/a.rs".to_owned(),
            first_line: Some(first),
            last_line: Some(last),
        }
    }

    fn reported_at(line: usize) -> Reported {
        Reported {
            check: "stubs".to_owned(),
            file: "src/a.rs".to_owned(),
            line,
            weight: Weight::Finding(Severity::Error),
            message: "unfinished code".to_owned(),
        }
    }

    fn case_file(expected: Vec<ExpectedPlace>) -> CaseFile {
        CaseFile {
            check: "stubs".to_owned(),
            description: "a stub".to_owned(),
            deleted: Vec::new(),
            also_caught_by: vec!["renamed_clones".to_owned()],
            expected,
        }
    }

    #[test]
    fn a_report_inside_the_planted_lines_catches_it() {
        assert!(place(3, 5).matches(&reported_at(3)));
        assert!(place(3, 5).matches(&reported_at(5)));
        assert!(!place(3, 5).matches(&reported_at(6)));
        let whole_file = ExpectedPlace {
            first_line: None,
            last_line: None,
            ..place(0, 0)
        };
        assert!(whole_file.matches(&reported_at(0)));
    }

    #[test]
    fn places_show_their_lines() {
        assert_eq!(place(3, 5).to_string(), "src/a.rs:3-5");
        let open_end = ExpectedPlace {
            last_line: None,
            ..place(3, 5)
        };
        assert_eq!(open_end.to_string(), "src/a.rs:3-");
        let whole_file = ExpectedPlace {
            first_line: None,
            ..open_end
        };
        assert_eq!(whole_file.to_string(), "src/a.rs");
    }

    #[test]
    fn each_report_catches_one_planted_place() {
        let outcome = compare(
            case_file(vec![place(3, 5), place(3, 5)]),
            "twice".to_owned(),
            vec![reported_at(4), reported_at(9)],
        );
        assert_eq!(outcome.caught_by_check, 1);
        assert_eq!(outcome.missed.len(), 1);
        assert_eq!(outcome.extra.len(), 1);
        assert_eq!(outcome.planted(), 2);
        assert_eq!(outcome.heaviest, Some(Weight::Finding(Severity::Error)));
    }

    #[test]
    fn a_report_goes_to_the_narrowest_place_it_matches() {
        let outcome = compare(
            case_file(vec![place(1, 10), place(3, 3)]),
            "nested".to_owned(),
            vec![reported_at(3), reported_at(5)],
        );
        assert_eq!(outcome.caught_by_check, 2);
        assert!(outcome.missed.is_empty() && outcome.extra.is_empty());
    }

    #[test]
    fn another_named_check_can_catch_a_planted_place_but_never_adds_extra_reports() {
        let clone = Reported {
            check: "renamed_clones".to_owned(),
            ..reported_at(4)
        };
        let unrelated = Reported {
            check: "unrelated".to_owned(),
            ..reported_at(4)
        };
        let far_clone = Reported {
            line: 20,
            ..clone.clone()
        };
        let outcome = compare(
            case_file(vec![place(3, 5)]),
            "clone".to_owned(),
            vec![unrelated, far_clone, clone],
        );
        assert_eq!((outcome.caught_by_check, outcome.caught_by_others), (0, 1));
        assert!(outcome.missed.is_empty() && outcome.extra.is_empty());
        assert_eq!(outcome.heaviest, None);
    }

    #[test]
    fn a_case_without_expected_places_is_negative() {
        let outcome = compare(
            case_file(Vec::new()),
            "none".to_owned(),
            vec![reported_at(1)],
        );
        assert!(outcome.is_negative());
        assert_eq!(outcome.extra.len(), 1);
    }

    #[test]
    fn a_change_for_a_person_weighs_more_than_an_error() {
        assert!(Weight::NeedsHuman > Weight::Finding(Severity::Error));
        assert!(Weight::Finding(Severity::Warning) > Weight::Finding(Severity::Info));
    }
}
