//! Random changes of real code through the reading, the metrics and the comparison: no input may make Pierzu panic.
//!
//! The fixed cases run with the other tests. The long run is ignored by default:
//! `PIERZU_FUZZ_SECONDS=3600 cargo test --release -p pierzu-metrics --test fuzz -- --ignored fuzz`.
//! `PIERZU_FUZZ_SEED` starts at another seed, and `PIERZU_FUZZ_SEEDS` adds the Rust and C++ files of a folder to the
//! fixtures. A failing input is written to `target/tmp/fuzz-failures/`, and so is the input of the case that runs.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_core::{
    AnalyzedFile, ComparedCode, FileTests, Finding, Health, MetricIds, Registry, RepoPath,
    apply_suppressions, became_test_code, compare, run_metrics_with_base, weakened_tests,
};
use pierzu_lang::{
    IgnoredMacros, LANGUAGES, Language, ParseSettings, language_for_path, parse_source_with,
    production_lines_of_code, read_source,
};
use pierzu_metrics::{Coverage, block_counts};
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FIXED_CASES: u64 = 40;
const MOST_FAILURES: usize = 5;

/// Text that the C++ lexer, the preprocessor lines, the macro handling and both grammars read in a special way.
const PIECES: [&str; 48] = [
    "{",
    "}",
    "(",
    ")",
    "[",
    "]",
    "<",
    ">",
    ";",
    ",",
    "::",
    "->*",
    ".*",
    "\"",
    "'",
    "R\"x(",
    ")x\"",
    "/*",
    "*/",
    "//",
    "\\\n",
    "\\",
    "\r",
    "\r\n",
    "\n",
    "\t",
    "\0",
    "#",
    "#if 0\n",
    "#else\n",
    "#endif\n",
    "#define API\n",
    "#define M(x) x\n",
    "#include <a/*b.h>\n",
    "API ",
    "API",
    "template <typename T> ",
    "operator",
    "[[nodiscard]] ",
    "__declspec(dllexport) ",
    "extern \"C\" {",
    "r#\"",
    "\"#",
    "b'",
    "'a ",
    "#[test]\n",
    "unsafe ",
    "// pierzu-ignore ",
];

struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(limit).unwrap()).unwrap()
    }

    fn range(&mut self, length: usize) -> std::ops::Range<usize> {
        let start = self.below(length + 1);
        let end = start + self.below((length - start).min(200) + 1);
        start..end
    }
}

struct Seed {
    path: PathBuf,
    text: Vec<u8>,
    /// `text` read as Pierzu reads a file.
    source: String,
}

fn seeds(extra: Option<PathBuf>) -> Vec<Seed> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut seeds = Vec::new();
    for folder in std::iter::once(fixtures).chain(extra) {
        collect(&folder, &mut seeds);
    }
    seeds.sort_by(|a, b| a.path.cmp(&b.path));
    assert!(seeds.len() > 50, "{} seeds", seeds.len());
    seeds
}

fn collect(folder: &Path, seeds: &mut Vec<Seed>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, seeds);
        } else if language_for_path(&path).is_some() {
            let text = std::fs::read(&path).unwrap();
            if text.len() < 200_000 {
                let source = read_source(&path).unwrap();
                seeds.push(Seed { path, text, source });
            }
        }
    }
}

/// One to eight changes of the seed's bytes, some of them taken from another seed.
fn mutated(random: &mut Random, seeds: &[Seed], text: &[u8]) -> Vec<u8> {
    let mut text = text.to_vec();
    for _ in 0..=random.below(8) {
        let range = random.range(text.len());
        match random.below(7) {
            0 => drop(text.drain(range)),
            1 => {
                let copy = text[range.clone()].to_vec();
                text.splice(range.end..range.end, copy);
            }
            2 => {
                let piece = PIECES[random.below(PIECES.len())].as_bytes();
                text.splice(range.start..range.start, piece.iter().copied());
            }
            3 => {
                let other = &seeds[random.below(seeds.len())].text;
                let part = random.range(other.len());
                text.splice(range, other[part].iter().copied());
            }
            4 => {
                if let Some(byte) = text.get_mut(range.start) {
                    *byte = u8::try_from(random.below(256)).unwrap();
                }
            }
            5 => {
                let piece = PIECES[random.below(PIECES.len())];
                text.splice(
                    range.start..range.start,
                    piece.repeat(random.below(300)).into_bytes(),
                );
            }
            _ => {
                let copy = text[range.clone()].to_vec();
                text.splice(range.start..range.start, copy.repeat(random.below(20)));
            }
        }
    }
    text
}

/// The metrics of a check, built once for every case.
struct Metrics {
    registry: Registry,
    ids: MetricIds,
}

impl Metrics {
    fn new() -> Self {
        let mut registry = Registry::new();
        let metrics = pierzu_metrics::all();
        let known: Vec<&'static str> = metrics.iter().map(|metric| metric.id()).collect();
        for metric in metrics {
            registry.register(metric);
        }
        let ids = MetricIds::new(known.clone(), known);
        Self { registry, ids }
    }

    fn checked(&self, files: &[AnalyzedFile], base: Option<&[AnalyzedFile]>) -> Vec<Finding> {
        let findings = run_metrics_with_base(&self.registry, files, base);
        apply_suppressions(files, findings, &self.ids).findings
    }

    /// What a check and a comparison do with a file, with what the file was before the change as the base.
    fn analyze(
        &self,
        language: &'static dyn Language,
        path: &str,
        [text, base]: [String; 2],
        settings: &ParseSettings,
    ) {
        let read = |text: String| -> Vec<AnalyzedFile> {
            let parsed = parse_source_with(language, path.into(), text, settings).ok();
            parsed
                .map(|parsed| language.analyze(RepoPath::new(path).unwrap(), parsed))
                .into_iter()
                .collect()
        };
        let (files, base_files) = (read(text), read(base));
        let findings = self.checked(&files, Some(&base_files));
        let base_findings = self.checked(&base_files, None);
        let sizes = files
            .iter()
            .map(|file| (file.path().clone(), production_lines_of_code(file)));
        Health::new(sizes, &findings);
        files.iter().map(Coverage::of).for_each(drop);
        let (blocks, base_blocks) = (block_counts(&files), block_counts(&base_files));
        let code = ComparedCode {
            files: &files,
            findings: &findings,
            blocks: &blocks,
        };
        let base_code = ComparedCode {
            files: &base_files,
            findings: &base_findings,
            blocks: &base_blocks,
        };
        compare(&base_code, &code);
        became_test_code(&base_files, &files, |_, _| true);
        let tests = |files: &[AnalyzedFile]| -> Vec<FileTests> {
            let tests = files.iter().map(|file| FileTests {
                file: file.path().clone(),
                tests: language.test_assertions(file.parsed(), &[]),
            });
            tests.collect()
        };
        weakened_tests(
            [&tests(&base_files), &tests(&files)],
            &HashSet::new(),
            || true,
        );
    }
}

/// Where the inputs that fail are written; `last-input` and `last-case` are the case that runs, so that an input that
/// stops the whole process (a stack overflow, an abort) is not lost.
fn failures_folder() -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fuzz-failures");
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// `None` when the case passes; else the input, written where it can be read again.
fn case(
    seed: u64,
    seeds: &[Seed],
    (metrics, [plain, with_macros]): (&Metrics, [&ParseSettings; 2]),
    folder: &Path,
) -> Option<String> {
    let mut random = Random::new(seed);
    let original = &seeds[random.below(seeds.len())];
    let mutant = mutated(&mut random, seeds, &original.text);
    let mut path = original.path.clone();
    if random.below(10) == 0 {
        let extensions: Vec<&str> = LANGUAGES
            .iter()
            .flat_map(|language| language.extensions())
            .copied()
            .collect();
        path.set_extension(extensions[random.below(extensions.len())]);
    }
    let language = language_for_path(&path).unwrap();
    let file_name = path.file_name().unwrap().to_string_lossy();
    let name = format!("src/{file_name}");
    let settings = if random.below(3) == 0 {
        plain
    } else {
        with_macros
    };
    let what = format!(
        "seed {seed}: {} changed, read as {name}, ignored macros {}",
        original.path.display(),
        std::ptr::eq(settings, with_macros)
    );
    let input = folder.join("last-input");
    std::fs::write(&input, &mutant).unwrap();
    std::fs::write(folder.join("last-case"), &what).unwrap();
    let run = || {
        let texts = [read_source(&input).unwrap(), original.source.clone()];
        metrics.analyze(language, &name, texts, settings);
    };
    if catch_unwind(AssertUnwindSafe(run)).is_ok() {
        return None;
    }
    let saved = folder.join(format!("seed-{seed}-{file_name}"));
    std::fs::copy(&input, &saved).unwrap();
    Some(format!("{what}: {}", saved.display()))
}

/// The fixed cases read only the fixtures and start at seed 1, so that `cargo test` does not depend on the variables of
/// a long run.
fn run(seconds: Option<u64>, first: u64, extra_seeds: Option<PathBuf>) {
    let seeds = seeds(extra_seeds);
    let folder = failures_folder();
    let metrics = Metrics::new();
    let with_macros = ParseSettings {
        ignored_macros: IgnoredMacros::new(["API".to_owned(), "M".to_owned()]).unwrap(),
        ..ParseSettings::default()
    };
    let settings = [&ParseSettings::default(), &with_macros];
    let start = Instant::now();
    let (mut cases, mut failures) = (0, Vec::new());
    for seed in first.. {
        let is_over = match seconds {
            Some(seconds) => start.elapsed() > Duration::from_secs(seconds),
            None => cases >= FIXED_CASES,
        };
        if is_over || failures.len() >= MOST_FAILURES {
            break;
        }
        failures.extend(case(seed, &seeds, (&metrics, settings), &folder));
        cases += 1;
    }
    println!(
        "{cases} cases from {} seeds in {:?}",
        seeds.len(),
        start.elapsed()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn random_changes_of_real_code_never_panic() {
    run(None, 1, None);
}

#[test]
#[ignore = "runs for PIERZU_FUZZ_SECONDS (default 60)"]
fn fuzz_the_whole_analysis_for_a_time() {
    let number = |name: &str, default: u64| {
        std::env::var(name).map_or(default, |text| text.parse().unwrap())
    };
    let extra_seeds = std::env::var_os("PIERZU_FUZZ_SEEDS").map(PathBuf::from);
    if let Some(folder) = &extra_seeds {
        println!("seeds from the fixtures and {}", folder.display());
    }
    run(
        Some(number("PIERZU_FUZZ_SECONDS", 60)),
        number("PIERZU_FUZZ_SEED", 1),
        extra_seeds,
    );
}
