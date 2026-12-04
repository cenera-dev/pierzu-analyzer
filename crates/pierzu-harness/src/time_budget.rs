//! `pierzu-harness time-budget`: how long a release build of Pierzu takes on a generated C++ project of 1,000 files. A
//! check of the whole project must stay within a fixed time, and a check of a change within twice the time of the whole
//! check and one second.

use pierzu_git::TemporaryFolder;
use std::fmt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

const FILES: usize = 1000;
const CHANGED_FILES: usize = 20;
const RUNS: usize = 3;
/// Far above what a laptop needs, so that a slower CI machine passes.
const WHOLE_PROJECT_BUDGET: Duration = Duration::from_secs(5);

pub struct Times {
    pub whole_project: Duration,
    pub change: Duration,
}

impl Times {
    pub fn change_budget(&self) -> Duration {
        self.whole_project * 2 + Duration::from_secs(1)
    }

    /// One message per budget that a time is over.
    pub fn over_budget(&self) -> Vec<String> {
        let mut over = Vec::new();
        if self.whole_project > WHOLE_PROJECT_BUDGET {
            let time = self.whole_project;
            over.push(format!(
                "whole project: {time:?}, more than {WHOLE_PROJECT_BUDGET:?}"
            ));
        }
        if self.change > self.change_budget() {
            let (time, budget) = (self.change, self.change_budget());
            over.push(format!("change: {time:?}, more than {budget:?}"));
        }
        over
    }
}

impl fmt::Display for Times {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{FILES} files: whole project {:?}, change {:?} (median of {RUNS} runs)",
            self.whole_project, self.change
        )
    }
}

/// Measures the program `pierzu`, which must be a release build to measure what users see.
pub fn measure(pierzu: &Path) -> Result<Times, String> {
    let project = Project::new()?;
    let root = project.folder.path();
    let (whole_project, report) = median_time(pierzu, root, &[])?;
    if report["summary"]["files"] != FILES {
        return Err(format!(
            "not every file is analyzed: {}",
            report["summary"]["files"]
        ));
    }
    let lines = report["summary"]["measured"]["lines"].clone();
    let (change, report) = median_time(pierzu, root, &["--changed-since", "main"])?;
    if report["measured"]["lines"] != lines {
        return Err("a change check does not read the whole project".to_owned());
    }
    Ok(Times {
        whole_project,
        change,
    })
}

/// About 55 lines of C++ with classes, branches, loops and a few findings; `NUMBER` makes each file different, and a
/// change adds a branch at `EXTRA`.
const SOURCE: &str = r#"#include <vector>
#include <string>

namespace moduleNUMBER {

class ShapeNUMBER {
public:
    explicit ShapeNUMBER(int size) : size_(size) {}
    int area() const { return size_ * size_; }
    int perimeter() const { return 4 * size_; }

private:
    int size_;
};

int totalNUMBER(const std::vector<int>& values) {
    int total = 0;
    for (int n : values) {
        if (n > 10) {
            total += n;
        } else if (n < 0) {
            total -= n;
        } else {
            total += 1;
        }
EXTRA    }
    return total;
}

std::string nameNUMBER(int kind) {
    switch (kind) {
    case 0: return "zero";
    case 1: return "one";
    case 2: return "two";
    default: return "many";
    }
}

int scaledNUMBER(int value, int factor) {
    int result = value;
    while (result < 1000 && factor > 1) {
        result *= factor;
        if (result % 7 == 0) {
            break;
        }
    }
    return result + static_cast<int>(value * 0.5);
}

void storeNUMBER(int* target, int value) {
    if (target != nullptr) {
        *target = value + NUMBER;
    }
}

}  // namespace moduleNUMBER
"#;

fn source(number: usize, changed: bool) -> String {
    let extra = if changed {
        "    if (n > 7) { total += n * 3; }
"
    } else {
        ""
    };
    SOURCE
        .replace("NUMBER", &number.to_string())
        .replace("EXTRA", extra)
}

/// A repository whose last commit has the files, and a working tree where some of them changed.
struct Project {
    folder: TemporaryFolder,
}

impl Project {
    fn new() -> Result<Self, String> {
        let folder = TemporaryFolder::new().map_err(|error| error.to_string())?;
        let project = Self { folder };
        project.git(&["init", "--quiet", "--initial-branch=main"])?;
        for (key, value) in [
            ("user.name", "Pierzu"),
            ("user.email", "pierzu@example.com"),
            ("core.autocrlf", "false"),
            ("commit.gpgsign", "false"),
        ] {
            project.git(&["config", key, value])?;
        }
        for number in 0..FILES {
            project.write(number, false)?;
        }
        project.git(&["add", "--all"])?;
        project.git(&["commit", "--quiet", "-m", "files"])?;
        for number in 0..CHANGED_FILES {
            project.write(number * (FILES / CHANGED_FILES), true)?;
        }
        Ok(project)
    }

    fn write(&self, number: usize, changed: bool) -> Result<(), String> {
        let folder = self.folder.path().join(format!("src/part{}", number % 10));
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let path = folder.join(format!("file{number}.cpp"));
        std::fs::write(&path, source(number, changed))
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    fn git(&self, args: &[&str]) -> Result<(), String> {
        let output = isolated(Path::new("git"), self.folder.path())
            .args(args)
            .output()
            .map_err(|error| format!("cannot run git: {error}"))?;
        if output.status.success() {
            return Ok(());
        }
        let error = String::from_utf8_lossy(&output.stderr);
        Err(format!("git {args:?}: {error}"))
    }
}

/// Without the Git settings of this machine, so that they do not change the times.
fn isolated(program: &Path, folder: &Path) -> Command {
    let mut command = Command::new(program);
    for (variable, _) in std::env::vars_os() {
        if variable.to_string_lossy().starts_with("GIT_") {
            command.env_remove(variable);
        }
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("LC_ALL", "C")
        .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir())
        .current_dir(folder);
    command
}

/// `pierzu check . --format json <args>`: its time and its report.
fn check(
    pierzu: &Path,
    root: &Path,
    args: &[&str],
) -> Result<(Duration, serde_json::Value), String> {
    let start = Instant::now();
    let output = isolated(pierzu, root)
        .args(["check", ".", "--format", "json"])
        .args(args)
        .output()
        .map_err(|error| format!("cannot run pierzu: {error}"))?;
    let time = start.elapsed();
    if !matches!(output.status.code(), Some(0 | 1)) {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(format!("pierzu check {args:?}: {error}"));
    }
    let report = serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())?;
    Ok((time, report))
}

/// The median time of the runs, after one run that fills the file cache and gives the report.
fn median_time(
    pierzu: &Path,
    root: &Path,
    args: &[&str],
) -> Result<(Duration, serde_json::Value), String> {
    let (_, report) = check(pierzu, root, args)?;
    let mut times = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        times.push(check(pierzu, root, args)?.0);
    }
    times.sort();
    Ok((times[RUNS / 2], report))
}
