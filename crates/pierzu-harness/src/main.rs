//! `pierzu-harness fixtures [dir]`: runs every metric on `dir/<metric>/` (default `fixtures`) and reports mismatches,
//! for the languages in `CHECKED_LANGUAGES`.
//!
//! `pierzu-harness corpus <folder>...`: prints what Pierzu measures and finds in each project.
//!
//! `pierzu-harness fuzz [--seconds N] [--first-seed N] [--seeds <folder>]`: changes the fixtures (and the Rust and C++
//! files of `--seeds`) at random for N seconds (default 60) and reports each input that makes Pierzu panic.
//!
//! `pierzu-harness time-budget`: builds Pierzu in release mode and checks that it stays within its time budget on a
//! generated C++ project.
//!
//! `pierzu-harness evaluate <evaluation folder> <report.html> [project folder...]`: measures each check on the planted
//! cases and on the projects, and writes the report.

use pierzu_harness::corpus::{self, Build};
use pierzu_harness::evaluation;
use pierzu_harness::fuzz::{Fuzz, Length, fuzz};
use pierzu_harness::{CHECKED_LANGUAGES, check_fixture, time_budget};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE_ERROR: u8 = 2;
const USAGE: &str = concat!(
    "usage: pierzu-harness fixtures [dir] | corpus <folder>... ",
    "| fuzz [--seconds N] [--first-seed N] [--seeds <folder>] | time-budget ",
    "| evaluate <evaluation folder> <report.html> [project folder...]"
);

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let command = args.next().unwrap_or_default();
    let paths: Vec<PathBuf> = args.map(PathBuf::from).collect();
    match (command.to_str(), &paths[..]) {
        (Some("fixtures"), []) => check_fixtures(Path::new("fixtures")),
        (Some("fixtures"), [root]) => check_fixtures(root),
        (Some("corpus"), [_, ..]) => measure_corpus(&paths),
        (Some("fuzz"), options) => match fuzz_options(options) {
            Some(options) => fuzz_for_a_time(&options),
            None => usage_error(),
        },
        (Some("time-budget"), []) => check_time_budget(),
        (Some("evaluate"), [cases, report, projects @ ..]) => evaluate(cases, report, projects),
        _ => usage_error(),
    }
}

fn usage_error() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(USAGE_ERROR)
}

/// The fixtures and `target/tmp/fuzz-failures/` of this repository, from whatever folder the command starts in.
fn fuzz_options(options: &[PathBuf]) -> Option<Fuzz> {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut fuzz = Fuzz {
        length: Length::Seconds(60),
        first_seed: 1,
        seed_folders: vec![repository.join("fixtures")],
        failures_folder: repository.join("target/tmp/fuzz-failures"),
    };
    for pair in options.chunks(2) {
        let [name, value] = pair else {
            return None;
        };
        let number = || value.to_str()?.parse().ok();
        match name.to_str()? {
            "--seconds" => fuzz.length = Length::Seconds(number()?),
            "--first-seed" => fuzz.first_seed = number()?,
            "--seeds" => fuzz.seed_folders.push(value.clone()),
            _ => return None,
        }
    }
    Some(fuzz)
}

fn fuzz_for_a_time(options: &Fuzz) -> ExitCode {
    let fuzzed = match fuzz(options) {
        Ok(fuzzed) => fuzzed,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(USAGE_ERROR);
        }
    };
    println!(
        "{} cases from {} seeds in {:?}",
        fuzzed.cases, fuzzed.seeds, fuzzed.time
    );
    for failure in &fuzzed.failures {
        println!("FAIL {failure}");
    }
    exit_code(!fuzzed.failures.is_empty())
}

fn check_time_budget() -> ExitCode {
    let times =
        corpus::build_pierzu(Build::Release).and_then(|pierzu| time_budget::measure(&pierzu));
    let times = match times {
        Ok(times) => times,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(USAGE_ERROR);
        }
    };
    println!("{times}");
    let over_budget = times.over_budget();
    for over in &over_budget {
        println!("FAIL {over}");
    }
    exit_code(!over_budget.is_empty())
}

fn check_fixtures(root: &Path) -> ExitCode {
    let mut failed = false;
    for metric in pierzu_metrics::all() {
        let id = metric.id();
        match check_fixture(metric, &root.join(id), CHECKED_LANGUAGES) {
            Ok(outcome) if outcome.passed() => println!("PASS {id}"),
            Ok(outcome) => {
                failed = true;
                print!("FAIL {id}\n{outcome}");
            }
            Err(error) => {
                failed = true;
                println!("FAIL {id}: {error}");
            }
        }
    }
    exit_code(failed)
}

fn measure_corpus(folders: &[PathBuf]) -> ExitCode {
    if let Some(missing) = folders.iter().find(|folder| !folder.is_dir()) {
        eprintln!("{}: not a folder", missing.display());
        return ExitCode::from(USAGE_ERROR);
    }
    let pierzu = match corpus::build_pierzu(Build::Release) {
        Ok(pierzu) => pierzu,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(USAGE_ERROR);
        }
    };
    let result = corpus::run(&pierzu, folders);
    print!("{}", result.table);
    for failure in &result.failures {
        println!("\nFAIL {failure}");
    }
    exit_code(!result.failures.is_empty())
}

fn evaluate(evaluation_folder: &Path, report: &Path, projects: &[PathBuf]) -> ExitCode {
    let work = evaluation::default_work_folder();
    let evaluation = corpus::build_pierzu(Build::Release)
        .and_then(|pierzu| evaluation::run(&pierzu, evaluation_folder, &work, projects));
    let evaluation = match evaluation {
        Ok(evaluation) => evaluation,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(USAGE_ERROR);
        }
    };
    if let Err(error) = std::fs::write(report, evaluation.html()) {
        eprintln!("{}: {error}", report.display());
        return ExitCode::from(USAGE_ERROR);
    }
    print!("{}", evaluation.summary());
    for failure in &evaluation.failures {
        println!("\nFAIL {failure}");
    }
    exit_code(!evaluation.failures.is_empty())
}

fn exit_code(failed: bool) -> ExitCode {
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
