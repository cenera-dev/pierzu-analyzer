//! Random changes of which it is known what every function was before: each one that got worse must be reported.
//! `PIERZU_RANDOM_SECONDS` runs it for longer than the fixed cases.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_core::{
    AnalyzedFile, BlockCounts, ComparedCode, Finding, Registry, RepoPath, Severity, Unit, UnitKind,
    compare, run_metrics,
};
use pierzu_lang::{language_for_path, parse_source};
use pierzu_metrics::block_counts;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

const FIXED_CASES: u64 = 150;
const METRICS: [&str; 4] = [
    "cyclomatic_complexity",
    "cognitive_complexity",
    "panicking_shortcuts",
    "unsafe_code",
];

struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(limit).unwrap()).unwrap()
    }
}

/// What tells functions apart for a reader: two in one file never have the same.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Key {
    owner: usize,
    name: usize,
    parameter: usize,
}

#[derive(Debug, Clone)]
struct Function {
    /// The function of the base that it was; `None` for a new one.
    origin: Option<usize>,
    key: Key,
    branches: Vec<usize>,
    serious: usize,
    harmless: usize,
    /// The suppression and where it is written.
    suppression: Option<(usize, Place)>,
    comment_after: bool,
    one_line: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    FirstLine,
    Body,
    After,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Code {
    Rust,
    Cpp,
}

type Files = Vec<Vec<Function>>;

fn render(code: Code, function: &Function) -> String {
    let Key {
        owner,
        name,
        parameter,
    } = function.key;
    let branches: String = function
        .branches
        .iter()
        .map(|n| match code {
            Code::Rust => format!("    if p > {n} {{ go{n}(); }}\n"),
            Code::Cpp => format!("    if (p > {n}) {{ go{n}(); }}\n"),
        })
        .collect();
    let (serious, harmless) = match code {
        Code::Rust => ("    h().unwrap();\n", "    h().expect(\"it\");\n"),
        Code::Cpp => ("    (long)p;\n", "    static_cast<int>(p);\n"),
    };
    let matches = serious.repeat(function.serious) + &harmless.repeat(function.harmless);
    let suppression = |place: Place| {
        let here = function.suppression.filter(|(_, at)| *at == place);
        here.map(|(id, _)| match (code, place) {
            (Code::Rust, Place::Body) => {
                format!(
                    "    #[allow(clippy::unwrap_used)]
    let y = {id};
"
                )
            }
            (Code::Rust, _) => format!("#[allow(clippy::lint_{id})] "),
            (Code::Cpp, Place::Body) => format!(
                "    g(); /* NOLINT(check-{id}) */
"
            ),
            (Code::Cpp, Place::FirstLine) => format!(" /* NOLINT(check-{id}) */"),
            (Code::Cpp, Place::After) => format!(" // NOLINT(check-{id})"),
        })
        .unwrap_or_default()
    };
    let inside = suppression(Place::Body) + &branches + &matches;
    let comment = match (suppression(Place::After), function.comment_after) {
        (text, true) if text.is_empty() => " // old".to_owned(),
        (text, _) => text,
    };
    let text = match code {
        Code::Rust => format!(
            "{}fn f{name}(p: P{parameter}) {{\n{inside}}}",
            suppression(Place::FirstLine)
        ),
        Code::Cpp => format!(
            "void T{owner}::f{name}(P{parameter} p) {{{}\n{inside}}}",
            suppression(Place::FirstLine)
        ),
    };
    let text = match function.one_line {
        true => text.replace('\n', " "),
        false => text,
    };
    match code {
        Code::Rust => {
            format!("impl H<P{parameter}> for T{owner} {{\n{text}{comment}\n}}\n")
        }
        Code::Cpp => format!("{text}{comment}\n"),
    }
}

struct Project {
    files: Vec<AnalyzedFile>,
    findings: Vec<Finding>,
    blocks: BlockCounts,
}

impl Project {
    fn new(code: Code, files: &Files) -> Self {
        let extension = if code == Code::Rust { "rs" } else { "cpp" };
        let files: Vec<AnalyzedFile> = files
            .iter()
            .enumerate()
            .map(|(number, functions)| {
                let path = format!("src/m{number}.{extension}");
                let source: String = functions.iter().map(|one| render(code, one)).collect();
                let language = language_for_path(Path::new(&path)).unwrap();
                let parsed = parse_source(language, path.clone().into(), source).unwrap();
                assert!(!parsed.has_parse_errors());
                language.analyze(RepoPath::new(&path).unwrap(), parsed)
            })
            .collect();
        let mut registry = Registry::new();
        for metric in pierzu_metrics::all() {
            registry.register(metric);
        }
        Self {
            findings: run_metrics(&registry, &files),
            blocks: block_counts(&files),
            files,
        }
    }

    fn analysis(&self) -> ComparedCode<'_> {
        ComparedCode {
            files: &self.files,
            findings: &self.findings,
            blocks: &self.blocks,
        }
    }

    fn unit(&self, file: usize, at: usize) -> &Unit {
        let units = self.files[file].units().iter();
        let mut functions = units.filter(|unit| unit.kind == UnitKind::Function);
        functions.nth(at).unwrap()
    }

    fn text(&self, file: usize, at: usize) -> String {
        let source = self.files[file].parsed().source();
        let words = source[self.unit(file, at).bytes.clone()].split_whitespace();
        words.collect::<Vec<_>>().join(" ")
    }

    /// How bad `metric` is on a function: its value, or how many matches are at least a Warning.
    fn value(&self, file: usize, at: usize, metric: &str) -> u64 {
        let unit = self.unit(file, at);
        let path = self.files[file].path();
        let found = self.findings.iter().filter(|finding| {
            finding.file() == path && finding.unit() == unit.name && finding.metric() == metric
        });
        found
            .filter(|finding| finding.severity() >= Severity::Warning)
            .map(|finding| finding.value() as u64)
            .sum()
    }
}

fn random_function(random: &mut Random) -> Function {
    let count = [1, 3, 8, 12, 14, 18, 30][random.below(7)];
    let first = [0, 0, 5, 40][random.below(4)];
    Function {
        origin: None,
        key: Key {
            owner: random.below(2),
            name: random.below(2),
            parameter: random.below(3),
        },
        branches: (first..first + count).collect(),
        serious: [0, 0, 1, 2][random.below(4)],
        harmless: [0, 0, 1, 2][random.below(4)],
        suppression: None,
        comment_after: random.below(4) == 0,
        one_line: random.below(4) == 0,
    }
}

fn random_place(random: &mut Random, code: Code) -> Place {
    match (random.below(3), code) {
        (0, _) => Place::FirstLine,
        (1, Code::Cpp) => Place::After,
        _ => Place::Body,
    }
}

fn add(file: &mut Vec<Function>, function: Function, random: &mut Random) -> bool {
    if file.iter().any(|other| other.key == function.key) {
        return false;
    }
    let at = random.below(file.len() + 1);
    file.insert(at, function);
    true
}

fn rename(file: &mut [Function], at: usize, key: Key) {
    if file.iter().all(|other| other.key != key) {
        file[at].key = key;
    }
}

/// A place to edit: half of the edits of a change are near the one before, in a function with the same name or any other
/// of its file.
fn related(
    files: &Files,
    random: &mut Random,
    last: Option<(usize, usize)>,
) -> Option<(usize, usize)> {
    let number = match last {
        Some((file, _)) if random.below(2) == 0 => file,
        _ => random.below(files.len()),
    };
    let functions = &files[number];
    let before = last.filter(|(file, _)| *file == number);
    let key = before
        .and_then(|(_, at)| functions.get(at))
        .map(|one| &one.key);
    let overloads: Vec<usize> = (0..functions.len())
        .filter(|&at| {
            key.is_some_and(|key| {
                let other = &functions[at].key;
                (other.owner, other.name) == (key.owner, key.name) && other != key
            })
        })
        .collect();
    let at = match overloads.len() {
        0 if functions.is_empty() => return None,
        0 => random.below(functions.len()),
        count => overloads[random.below(count)],
    };
    Some((number, at))
}

fn edit(
    files: &mut Files,
    place: Option<(usize, usize)>,
    random: &mut Random,
    code: Code,
    next_suppression: &mut usize,
) {
    let Some((number, at)) = place else {
        return;
    };
    let to = random.below(files.len());
    let key = files[number][at].key.clone();
    match random.below(14) {
        0 => {
            files[number].remove(at);
        }
        1 => {
            let function = files[number].remove(at);
            if !add(&mut files[to], function.clone(), random) {
                files[number].insert(at, function);
            }
        }
        2 => {
            let mut copy = files[number][at].clone();
            copy.origin = None;
            copy.key.name = random.below(4);
            add(&mut files[to], copy, random);
        }
        3 => {
            let new = random_function(random);
            add(&mut files[to], new, random);
        }
        4 => {
            let name = random.below(4);
            rename(&mut files[number], at, Key { name, ..key });
        }
        5 => {
            let owner = random.below(3);
            rename(&mut files[number], at, Key { owner, ..key });
        }
        6 => {
            let parameter = random.below(4);
            rename(&mut files[number], at, Key { parameter, ..key });
        }
        7 => {
            let more = 1 + random.below(20);
            let first = 60 + random.below(5);
            files[number][at].branches.extend(first..first + more);
        }
        8 => {
            let branches = &mut files[number][at].branches;
            let left = 1 + random.below(branches.len());
            branches.truncate(left);
        }
        9 => files[number][at].serious = random.below(4),
        10 => files[number][at].harmless = random.below(4),
        11 => {
            let place = random_place(random, code);
            *next_suppression += 1;
            files[number][at].suppression = Some((*next_suppression, place));
        }
        12 => files[number][at].one_line = !files[number][at].one_line,
        _ => files[number][at].comment_after = !files[number][at].comment_after,
    }
}

/// A case: the code before and after, and what is known about it.
struct Case {
    code: Code,
    before: Files,
    after: Files,
    base: Project,
    change: Project,
}

impl Case {
    fn new(seed: u64) -> Self {
        let mut random = Random::new(seed);
        let code = [Code::Rust, Code::Cpp][random.below(2)];
        let mut next_suppression = 0;
        let mut before: Files = vec![Vec::new(), Vec::new()];
        for file in &mut before {
            for _ in 0..4 {
                let mut function = random_function(&mut random);
                if random.below(4) == 0 {
                    next_suppression += 1;
                    let place = random_place(&mut random, code);
                    function.suppression = Some((next_suppression, place));
                }
                add(file, function, &mut random);
            }
        }
        for (id, function) in before.iter_mut().flatten().enumerate() {
            function.origin = Some(id);
        }
        let mut after = before.clone();
        let mut last = None;
        for _ in 0..1 + random.below(5) {
            let place = related(&after, &mut random, last.take());
            edit(&mut after, place, &mut random, code, &mut next_suppression);
            last = place;
        }
        Self {
            code,
            base: Project::new(code, &before),
            change: Project::new(code, &after),
            before,
            after,
        }
    }

    /// Where each function of the base is, by its number.
    fn base_places(&self) -> HashMap<usize, (usize, usize)> {
        places(&self.before)
            .filter_map(|(file, at)| Some((self.before[file][at].origin?, (file, at))))
            .collect()
    }

    /// What `compare` does not report although it should, and how many reports are of functions that did not get worse.
    fn problems(&self) -> (Vec<String>, usize) {
        let found = compare(&self.base.analysis(), &self.change.analysis());
        for _ in 0..4 {
            assert!(compare(&self.base.analysis(), &self.change.analysis()) == found);
        }
        let reported: Vec<(&RepoPath, &str, &str)> = found
            .iter()
            .filter(|regression| regression.fails())
            .map(|regression| regression.finding())
            .map(|finding| (finding.file(), finding.unit(), finding.metric()))
            .collect();
        let base_places = self.base_places();
        let mut silent = Vec::new();
        let mut false_alarms = 0;
        for (file, at) in places(&self.after) {
            let function = &self.after[file][at];
            let unit = self.change.unit(file, at);
            let path = self.change.files[file].path();
            let origin = function.origin.map(|id| base_places[&id]);
            for metric in METRICS {
                let value = self.change.value(file, at, metric);
                let old = origin.map_or(0, |(file, at)| self.base.value(file, at, metric));
                let is_reported = reported.contains(&(path, &unit.name, metric));
                if value <= old {
                    false_alarms += usize::from(is_reported);
                } else if !is_reported
                    && !self.has_a_documented_excuse((file, at), metric, value)
                    && !self.is_as_frequent_as_before((file, at))
                    && !self.has_a_reported_twin((file, at), metric, &reported)
                {
                    silent.push(format!("{path} {} {metric} {old}>{value}", unit.name));
                }
            }
        }
        silent.extend(self.silent_suppressions(&reported));
        (silent, false_alarms)
    }

    /// The limits of the comparison: a function that is new, moved or renamed can take the place of an old one that is no
    /// better and that is gone from its place too.
    fn has_a_documented_excuse(&self, place: (usize, usize), metric: &str, value: u64) -> bool {
        let (file, at) = place;
        let stays = |id: usize, (file, at): (usize, usize)| {
            let key = &self.before[file][at].key;
            let same = |function: &&Function| function.origin == Some(id) && function.key == *key;
            self.after[file].iter().any(|function| same(&function))
        };
        let base_places = self.base_places();
        let own = self.after[file][at].origin;
        if own.is_some_and(|id| stays(id, base_places[&id])) {
            return false;
        }
        base_places.iter().any(|(&id, &(old_file, old_at))| {
            Some(id) != own
                && !stays(id, (old_file, old_at))
                && self.base.value(old_file, old_at, metric) >= value
        })
    }

    /// A function with a text of the base is a moved one, unless there are more with that text than before.
    fn is_as_frequent_as_before(&self, (file, at): (usize, usize)) -> bool {
        let text = self.change.text(file, at);
        let count = |project: &Project, files: &Files| {
            let places = places(files);
            let texts = places.map(|(file, at)| project.text(file, at));
            texts.filter(|other| *other == text).count()
        };
        count(&self.change, &self.after) <= count(&self.base, &self.before)
    }

    /// Of two functions with the same text it is not known which one is the copy.
    fn has_a_reported_twin(
        &self,
        (file, at): (usize, usize),
        metric: &str,
        reported: &[(&RepoPath, &str, &str)],
    ) -> bool {
        let text = render(self.code, &self.after[file][at]);
        places(&self.after).any(|(other, place)| {
            let path = self.change.files[other].path();
            let unit = self.change.unit(other, place);
            render(self.code, &self.after[other][place]) == text
                && reported.contains(&(path, &unit.name, metric))
        })
    }

    /// A file with one suppression more, from which none went away, has a report.
    fn silent_suppressions(&self, reported: &[(&RepoPath, &str, &str)]) -> Vec<String> {
        let texts = |files: &Files| -> BTreeMap<usize, String> {
            files
                .iter()
                .flatten()
                .filter(|function| function.origin.is_some())
                .filter_map(|function| Some((function.suppression?.0, render(self.code, function))))
                .collect()
        };
        let (old, new) = (texts(&self.before), texts(&self.after));
        let ids = |functions: &[Function]| -> Vec<usize> {
            let suppressions = functions.iter().filter_map(|one| one.suppression);
            suppressions.map(|(id, _)| id).collect()
        };
        let total = |files: &Files| -> usize { files.iter().map(|one| ids(one).len()).sum() };
        let has_grown = total(&self.after) > total(&self.before);
        let mut silent = Vec::new();
        for (file, functions) in self.after.iter().enumerate() {
            let here = ids(functions);
            let was_here = ids(&self.before[file]);
            let is_added = |id: &&usize| !old.contains_key(id);
            let distinct: HashSet<&usize> = here.iter().collect();
            let copies = here.len() - distinct.len();
            let is_inside = |id: &usize| {
                let mut functions = self.before[file].iter();
                functions.any(|one| {
                    let is_followed = one.one_line && one.comment_after;
                    !is_followed && one.suppression == Some((*id, Place::Body))
                })
            };
            let moved = |id: &usize| is_inside(id) && new.get(id) == old.get(id);
            // One that replaces another that moved away can pass, unless there are more in the project.
            let stays = |id: &usize| here.contains(id) || (has_grown && moved(id));
            let path = self.change.files[file].path();
            // The report can be in the file that a suppression moved to.
            let went_to = |id: &usize| {
                self.after
                    .iter()
                    .position(|functions| ids(functions).contains(id))
            };
            let moved_to: Vec<usize> = was_here
                .iter()
                .filter(|id| !here.contains(id))
                .filter_map(went_to)
                .collect();
            let is_there = |at: &RepoPath| {
                moved_to
                    .iter()
                    .any(|&other| self.change.files[other].path() == at)
            };
            let is_reported = reported.iter().any(|(at, _, metric)| {
                (*at == path || is_there(at)) && *metric == "lint_suppressions"
            });
            let has_more = here.iter().any(|id| is_added(&id)) || copies > 0;
            if has_more && was_here.iter().all(stays) && !is_reported {
                silent.push(format!("{path} lint_suppressions"));
            }
        }
        silent
    }

    fn show(&self) -> String {
        let text = |files: &Files| -> String {
            let files = files.iter().enumerate().map(|(number, functions)| {
                let functions: String = functions
                    .iter()
                    .map(|one| {
                        let Function { origin, key, .. } = one;
                        format!(
                            "    was {origin:?} {}::{}({}) branches {} from {:?} serious {} harmless {} {:?}{}{}\n",
                            key.owner,
                            key.name,
                            key.parameter,
                            one.branches.len(),
                            one.branches.first(),
                            one.serious,
                            one.harmless,
                            one.suppression,
                            if one.comment_after { " //" } else { "" },
                            if one.one_line { " one line" } else { "" }
                        )
                    })
                    .collect();
                format!("  file {number}\n{functions}")
            });
            files.collect()
        };
        format!(
            "{:?}\n before\n{} after\n{}",
            self.code,
            text(&self.before),
            text(&self.after)
        )
    }
}

fn places(files: &Files) -> impl Iterator<Item = (usize, usize)> {
    let files = files.iter().enumerate();
    files.flat_map(|(file, functions)| (0..functions.len()).map(move |at| (file, at)))
}

#[test]
fn every_function_that_got_worse_is_reported() {
    let seconds = std::env::var("PIERZU_RANDOM_SECONDS").ok();
    let seconds: Option<u64> = seconds.map(|text| text.parse().unwrap());
    let first: u64 = std::env::var("PIERZU_RANDOM_SEED").map_or(1, |text| text.parse().unwrap());
    let start = Instant::now();
    let (mut cases, mut alarms, mut failures) = (0, 0, Vec::new());
    for seed in first..first + 10_000_000 {
        let is_over = match seconds {
            Some(seconds) => start.elapsed() > Duration::from_secs(seconds),
            None => cases >= FIXED_CASES,
        };
        if is_over || failures.len() >= 3 {
            break;
        }
        let case = Case::new(seed);
        let (silent, false_alarms) = case.problems();
        cases += 1;
        alarms += usize::from(false_alarms > 0);
        if !silent.is_empty() {
            failures.push(format!("seed {seed}: {silent:?}\n{}", case.show()));
        }
    }
    println!("{cases} cases, {alarms} with a false alarm");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
