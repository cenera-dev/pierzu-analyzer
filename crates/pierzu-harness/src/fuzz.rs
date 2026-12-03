//! `pierzu-harness fuzz`: random changes of real code through the reading, the metrics and the comparison. No input may
//! make Pierzu panic.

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

const MOST_FAILURES: usize = 5;
/// Fewer files mean that a folder is wrong, not that there is little to change.
const FEWEST_SEEDS: usize = 50;
const LARGEST_SEED_BYTES: usize = 200_000;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    Cases(u64),
    Seconds(u64),
}

pub struct Fuzz {
    pub length: Length,
    pub first_seed: u64,
    /// The Rust and C++ files under these folders are the code that is changed at random.
    pub seed_folders: Vec<PathBuf>,
    /// Each failing input is written there. `last-input` and `last-case` are the case that runs, so that an input that
    /// stops the whole process (a stack overflow, an abort) is not lost.
    pub failures_folder: PathBuf,
}

pub struct Fuzzed {
    pub cases: u64,
    pub seeds: usize,
    pub time: Duration,
    /// One line per input that made Pierzu panic, with the file where it is written; at most five.
    pub failures: Vec<String>,
}

/// Runs cases until `fuzz.length` is over or five inputs fail. An error is a problem of the run, not of Pierzu.
pub fn fuzz(fuzz: &Fuzz) -> Result<Fuzzed, String> {
    let seeds = seeds(&fuzz.seed_folders)?;
    let folder = &fuzz.failures_folder;
    std::fs::create_dir_all(folder).map_err(|error| at(folder, &error))?;
    let metrics = Metrics::new();
    let with_macros = ParseSettings {
        ignored_macros: IgnoredMacros::new(["API".to_owned(), "M".to_owned()])?,
        ..ParseSettings::default()
    };
    let settings = [&ParseSettings::default(), &with_macros];
    let start = Instant::now();
    let (mut cases, mut failures) = (0, Vec::new());
    for seed in fuzz.first_seed.. {
        let is_over = match fuzz.length {
            Length::Seconds(seconds) => start.elapsed() > Duration::from_secs(seconds),
            Length::Cases(count) => cases >= count,
        };
        if is_over || failures.len() >= MOST_FAILURES {
            break;
        }
        failures.extend(case(seed, &seeds, (&metrics, settings), folder)?);
        cases += 1;
    }
    Ok(Fuzzed {
        cases,
        seeds: seeds.len(),
        time: start.elapsed(),
        failures,
    })
}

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
        let limit = u64::try_from(limit).unwrap_or(u64::MAX).max(1);
        usize::try_from(self.next() % limit).unwrap_or_default()
    }

    fn range(&mut self, length: usize) -> std::ops::Range<usize> {
        let start = self.below(length + 1);
        let end = start + self.below((length - start).min(200) + 1);
        start..end
    }

    fn byte(&mut self) -> u8 {
        u8::try_from(self.below(256)).unwrap_or_default()
    }
}

struct Seed {
    path: PathBuf,
    text: Vec<u8>,
    /// `text` read as Pierzu reads a file.
    source: String,
}

fn seeds(folders: &[PathBuf]) -> Result<Vec<Seed>, String> {
    let mut seeds = Vec::new();
    for folder in folders {
        collect(folder, &mut seeds)?;
    }
    seeds.sort_by(|a, b| a.path.cmp(&b.path));
    if seeds.len() <= FEWEST_SEEDS {
        let folders: Vec<String> = folders
            .iter()
            .map(|one| one.display().to_string())
            .collect();
        let count = seeds.len();
        return Err(format!(
            "only {count} Rust and C++ files in {}",
            folders.join(", ")
        ));
    }
    Ok(seeds)
}

fn collect(folder: &Path, seeds: &mut Vec<Seed>) -> Result<(), String> {
    let entries = std::fs::read_dir(folder).map_err(|error| at(folder, &error))?;
    for entry in entries {
        let entry = entry.map_err(|error| at(folder, &error))?;
        let path = entry.path();
        // A link to a folder above it would make the walk endless.
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_folder {
            collect(&path, seeds)?;
        } else if language_for_path(&path).is_some() {
            seeds.extend(seed(path)?);
        }
    }
    Ok(())
}

fn seed(path: PathBuf) -> Result<Option<Seed>, String> {
    let text = std::fs::read(&path).map_err(|error| at(&path, &error))?;
    if text.len() >= LARGEST_SEED_BYTES {
        return Ok(None);
    }
    let source = read_source(&path).map_err(|error| error.to_string())?;
    Ok(Some(Seed { path, text, source }))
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
                let byte = random.byte();
                if let Some(at) = text.get_mut(range.start) {
                    *at = byte;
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
        path: &RepoPath,
        [text, base]: [String; 2],
        settings: &ParseSettings,
    ) {
        let read = |text: String| -> Vec<AnalyzedFile> {
            let parsed = parse_source_with(language, path.as_str().into(), text, settings).ok();
            let analyzed = parsed.map(|parsed| language.analyze(path.clone(), parsed));
            analyzed.into_iter().collect()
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

/// Mostly the path of the seed; sometimes with the extension of another language.
fn read_as(random: &mut Random, path: &Path) -> PathBuf {
    let mut path = path.to_path_buf();
    if random.below(10) == 0 {
        let extensions: Vec<&str> = LANGUAGES
            .iter()
            .flat_map(|language| language.extensions())
            .copied()
            .collect();
        path.set_extension(extensions[random.below(extensions.len())]);
    }
    path
}

/// `None` when the case passes; else the input, written where it can be read again.
fn case(
    seed: u64,
    seeds: &[Seed],
    (metrics, [plain, with_macros]): (&Metrics, [&ParseSettings; 2]),
    folder: &Path,
) -> Result<Option<String>, String> {
    let mut random = Random::new(seed);
    let original = &seeds[random.below(seeds.len())];
    let mutant = mutated(&mut random, seeds, &original.text);
    let path = read_as(&mut random, &original.path);
    let language = language_for_path(&path).ok_or_else(|| at(&path, &"no language"))?;
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    let name = format!("src/{file_name}");
    let repo_path = RepoPath::new(Path::new(&name)).map_err(|error| at(&path, &error))?;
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
    std::fs::write(&input, &mutant).map_err(|error| at(&input, &error))?;
    let last_case = folder.join("last-case");
    std::fs::write(&last_case, &what).map_err(|error| at(&last_case, &error))?;
    let run = || {
        let texts = [read_source(&input)?, original.source.clone()];
        metrics.analyze(language, &repo_path, texts, settings);
        Ok::<(), pierzu_lang::ParseError>(())
    };
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(())) => Ok(None),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => {
            let saved = folder.join(format!("seed-{seed}-{file_name}"));
            std::fs::copy(&input, &saved).map_err(|error| at(&saved, &error))?;
            Ok(Some(format!("{what}: {}", saved.display())))
        }
    }
}

fn at(path: &Path, error: &dyn std::fmt::Display) -> String {
    format!("{}: {error}", path.display())
}
