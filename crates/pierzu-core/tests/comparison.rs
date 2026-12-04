// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_core::{
    AnalyzedFile, BlockCounts, ComparedCode, Ctx, Finding, FindingBasics, Location, Metric,
    MetricConfig, Occurrence, ParsedFile, Registry, RepoPath, Scope, Severity, Thresholds, Unit,
    UnitKind, compare, number_duplicate_names, run_metrics,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// As `pierzu_lang` does it: the units have the name of the file before theirs.
fn analyzed(path: &str, source: &str) -> AnalyzedFile {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse(source, None).unwrap();
    let parsed = ParsedFile::new(PathBuf::from(path), "rust", source.to_owned(), tree);
    let module = format!("crate::{}", path.trim_end_matches(".rs").replace('/', "::"));
    let mut units = vec![Unit::file(module.clone(), &parsed)];
    units.extend(function_units(&parsed, &module));
    number_duplicate_names(&mut units);
    AnalyzedFile::new(RepoPath::new(path).unwrap(), parsed, units)
}

fn function_units(parsed: &ParsedFile, module: &str) -> Vec<Unit> {
    let root = parsed.tree().root_node();
    let mut cursor = root.walk();
    root.children(&mut cursor)
        .filter(|node| node.kind() == "function_item")
        .map(|node| {
            let name = node.child_by_field_name("name").unwrap();
            let text = &parsed.source()[name.byte_range()];
            Unit::function(format!("{module}::{text}"), node, node, name)
        })
        .collect()
}

fn text_of<'a>(file: &'a AnalyzedFile, unit: &Unit) -> &'a str {
    &file.parsed().source()[unit.bytes.clone()]
}

fn functions(file: &AnalyzedFile) -> impl Iterator<Item = &Unit> {
    let units = file.units().iter();
    units.filter(|unit| unit.kind == UnitKind::Function)
}

/// The number of `if`, from 2.
struct Branches;

impl Metric for Branches {
    fn hint(&self) -> &'static str {
        ""
    }

    fn id(&self) -> &'static str {
        "branches"
    }
    fn version(&self) -> u32 {
        1
    }
    fn scope(&self) -> Scope {
        Scope::PerUnit
    }
    fn default_config(&self) -> MetricConfig {
        let thresholds = Thresholds {
            warn: 2.0,
            error: 4.0,
        };
        MetricConfig {
            thresholds: Some(thresholds),
            ..MetricConfig::default()
        }
    }
    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let (file, unit) = (ctx.file.unwrap(), ctx.unit.unwrap());
        let count = text_of(file, unit).matches("if ").count();
        let value = f64::from(u32::try_from(count).unwrap());
        let found = ctx.config.thresholds.unwrap().classify(value);
        let found = found.filter(|_| unit.kind == UnitKind::Function);
        let finding = found.map(|(severity, threshold)| {
            let basics = FindingBasics::of(self, file.location(unit), severity, String::new());
            Finding::measured(basics, "", value, Some(threshold))
        });
        finding.into_iter().collect()
    }
}

/// Every statement that starts with `word`: a presence rule.
struct Word {
    id: &'static str,
    word: &'static str,
    severity: Severity,
    kind: UnitKind,
}

impl Metric for Word {
    fn hint(&self) -> &'static str {
        ""
    }

    fn id(&self) -> &'static str {
        self.id
    }
    fn version(&self) -> u32 {
        1
    }
    fn scope(&self) -> Scope {
        Scope::PerUnit
    }
    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let (file, unit) = (ctx.file.unwrap(), ctx.unit.unwrap());
        if unit.kind != self.kind {
            return Vec::new();
        }
        let text = text_of(file, unit);
        let found: Vec<(usize, &str)> = text
            .lines()
            .enumerate()
            .filter(|(_, line)| line.trim_start().starts_with(self.word))
            .collect();
        Occurrence::number(found.iter().map(|(_, line)| line))
            .iter()
            .zip(&found)
            .map(|(occurrence, (line, _))| {
                let location = Location {
                    line: unit.start_line + line,
                    ..file.location(unit)
                };
                let basics = FindingBasics::of(self, location, self.severity, String::new());
                Finding::presence(basics, occurrence)
            })
            .collect()
    }
}

/// Functions with the same body, when it has the word `copied`.
struct Copies;

impl Metric for Copies {
    fn hint(&self) -> &'static str {
        ""
    }

    fn id(&self) -> &'static str {
        "copies"
    }
    fn version(&self) -> u32 {
        1
    }
    fn scope(&self) -> Scope {
        Scope::CrossFile
    }
    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let mut groups: BTreeMap<&str, Vec<(&AnalyzedFile, &Unit)>> = BTreeMap::new();
        for file in ctx.all_files {
            for unit in functions(file) {
                let text = text_of(file, unit);
                let body = &text[text.find('{').unwrap()..];
                if body.contains("copied") {
                    groups.entry(body).or_default().push((file, unit));
                }
            }
        }
        let groups = groups.iter().filter(|(_, members)| members.len() > 1);
        groups
            .flat_map(|(body, members)| {
                let size = f64::from(u32::try_from(members.len()).unwrap());
                members.iter().map(move |(file, unit)| {
                    let location = file.location(unit);
                    let basics =
                        FindingBasics::of(self, location, Severity::Warning, String::new());
                    Finding::measured(basics, &body.replace('#', ""), size, Some(2.0))
                })
            })
            .collect()
    }
}

/// As `Copies` sees them.
fn blocks(files: &[AnalyzedFile]) -> BlockCounts {
    let all = files.iter().flat_map(|file| {
        functions(file).map(|unit| {
            let text = text_of(file, unit);
            let body = text[text.find('{').unwrap()..].replace('#', "");
            (body.clone(), body)
        })
    });
    BlockCounts::new(all)
}

struct Project {
    blocks: BlockCounts,
    files: Vec<AnalyzedFile>,
    findings: Vec<Finding>,
}

impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        let mut files: Vec<AnalyzedFile> = files
            .iter()
            .map(|(path, source)| analyzed(path, source))
            .collect();
        files.sort_by(|a, b| a.path().cmp(b.path()));
        let mut registry = Registry::new();
        registry.register(Box::new(Branches));
        registry.register(Box::new(Copies));
        for (id, word, severity, kind) in [
            ("stops", "stop", Severity::Error, UnitKind::Function),
            ("notes", "note", Severity::Info, UnitKind::Function),
            ("attributes", "#[allow", Severity::Warning, UnitKind::File),
        ] {
            registry.register(Box::new(Word {
                id,
                word,
                severity,
                kind,
            }));
        }
        let findings = run_metrics(&registry, &files);
        Self {
            blocks: blocks(&files),
            files,
            findings,
        }
    }

    fn analysis(&self) -> ComparedCode<'_> {
        ComparedCode {
            blocks: &self.blocks,
            files: &self.files,
            findings: &self.findings,
        }
    }
}

/// `file:line metric status base>value`, and `info` for what does not fail.
fn reported(base: &[(&str, &str)], change: &[(&str, &str)]) -> Vec<String> {
    let (base, change) = (Project::new(base), Project::new(change));
    let first = compare(&base.analysis(), &change.analysis());
    for _ in 0..20 {
        let again = compare(&base.analysis(), &change.analysis());
        assert!(again == first, "each hash map has an order of its own");
    }
    first
        .iter()
        .map(|regression| {
            let finding = regression.finding();
            let status = format!("{:?}", regression.status()).to_lowercase();
            let before = regression.base_value().map(|value| format!("{value}>"));
            let fails = if regression.fails() { "" } else { " info" };
            format!(
                "{}:{} {} {status} {}{}{fails}",
                finding.file(),
                finding.line(),
                finding.metric(),
                before.unwrap_or_default(),
                finding.value()
            )
        })
        .collect()
}

#[track_caller]
fn check(base: &str, change: &str, expected: &[&str]) {
    assert_eq!(reported(&[("a.rs", base)], &[("a.rs", change)]), expected);
}

const TWO: &str = "fn f() {\n  if a {}\n  if b {}\n}\n";
const THREE: &str = "fn f() {\n  if a {}\n  if b {}\n  if c {}\n}\n";

#[test]
fn a_value_is_compared_with_that_of_the_base() {
    check("fn f() { if a {} }", TWO, &["a.rs:1 branches new 2"]);
    check("", TWO, &["a.rs:1 branches new 2"]);
    check(TWO, THREE, &["a.rs:1 branches worse 2>3"]);
    check(THREE, TWO, &[]);
    check(TWO, TWO, &[]);
    check(TWO, &TWO.replace("if b", "if x"), &[]);
    check(TWO, &format!("\n\n{TWO}"), &[]);
    check(TWO, &format!("fn g() {{}}\n{TWO}"), &[]);
}

#[test]
fn a_presence_rule_reports_the_surplus() {
    let one = "fn f() {\n  stop(1);\n}\n";
    let other = "fn f() {\n  stop(2);\n}\n";
    let both = "fn f() {\n  stop(2);\n  stop(1);\n}\n";
    check("fn f() {}", one, &["a.rs:2 stops new 1"]);
    check(one, both, &["a.rs:2 stops new 1"]);
    check(one, other, &[]);
    check(both, one, &[]);
    let twice = "fn f() {\n  stop(1);\n  stop(1);\n}\n";
    check(one, twice, &["a.rs:3 stops new 1"]);
    let two_more = "fn f() {\n  stop(1);\n  stop(2);\n  stop(3);\n}\n";
    let expected = ["a.rs:3 stops new 1", "a.rs:4 stops new 1"];
    check(one, two_more, &expected);
}

#[test]
fn only_warnings_errors_and_unreadable_code_fail() {
    let note = "fn f() {\n  note(1);\n}\n";
    check("fn f() {}", note, &["a.rs:2 notes new 1 info"]);
}

#[test]
fn a_function_with_the_same_text_is_not_new_wherever_it_is() {
    let g = "fn g() {}\n";
    let base = [("a.rs", TWO), ("b.rs", g)];
    let moved = format!("{g}{TWO}");
    let none: [&str; 0] = [];
    assert_eq!(reported(&base, &[("a.rs", ""), ("b.rs", &moved)]), none);
    assert_eq!(reported(&base, &[("b.rs", &moved)]), none);
    let new_file = [("a.rs", g), ("b.rs", g), ("c.rs", TWO)];
    assert_eq!(reported(&base, &new_file), none);
    let formatted = "fn f()\n{\n    if a\n    {\n    }\n    if b {}\n}\n";
    let moved = [("a.rs", g), ("b.rs", g), ("c.rs", formatted)];
    assert_eq!(reported(&base, &moved), none);
    let worse = [("a.rs", g), ("b.rs", g), ("c.rs", THREE)];
    assert_eq!(reported(&base, &worse), ["c.rs:1 branches new 3"]);
}

#[test]
fn a_function_that_moved_and_left_a_call_behind_is_not_new() {
    let call = "fn f() { b::f() }\nfn long() { x; y; z; }\n";
    let base = format!("{TWO}fn long() {{ x; y; z; }}\n");
    let change = [("a.rs", call), ("b.rs", TWO)];
    let none: [&str; 0] = [];
    assert_eq!(reported(&[("a.rs", &base)], &change), none);
}

#[test]
fn a_copy_is_new_and_its_original_is_not() {
    let copy = format!("{TWO}\n{}", TWO.replace("fn f", "fn g"));
    check(TWO, &copy, &["a.rs:6 branches new 2"]);
    let change = [("a.rs", TWO), ("b.rs", TWO)];
    let expected = ["b.rs:1 branches new 2"];
    assert_eq!(reported(&[("a.rs", TWO)], &change), expected);
    let changed_original = [("a.rs", &*TWO.replace("if b", "if x")), ("b.rs", TWO)];
    assert_eq!(reported(&[("a.rs", TWO)], &changed_original), expected);
}

#[test]
fn a_comment_that_becomes_code_is_not_the_same_text() {
    let comment = "fn f() {\n  // x stop(1);\n}\n";
    let code = "fn f() {\n  // x\n  stop(1);\n}\n";
    check(comment, code, &["a.rs:3 stops new 1"]);
}

#[test]
fn a_renamed_function_that_is_not_worse_is_not_new() {
    let renamed = |text: &str| text.replace("fn f", "fn g");
    check(TWO, &renamed(TWO), &[]);
    check(THREE, &renamed(TWO), &[]);
    check(TWO, &renamed(THREE), &["a.rs:1 branches worse 2>3"]);
    let other = "fn g() {\n  if x {} if y {} use_it(1, 2, 3, 4); use_that(5, 6, 7, 8)\n}\n";
    check(TWO, other, &["a.rs:1 branches new 2"]);
    let two_functions = format!("{}\n{}", renamed(TWO), TWO.replace("fn f", "fn h"));
    check(TWO, &two_functions, &["a.rs:6 branches new 2"]);
    let kept = format!("fn f() {{}}\n{}", renamed(TWO));
    check(TWO, &kept, &["a.rs:2 branches new 2"]);
    let stop = "fn f() {\n  stop(1);\n}\n";
    check(stop, &renamed(&stop.replace('1', "2")), &[]);
    check(stop, &renamed(TWO), &["a.rs:1 branches new 2"]);
}

#[test]
fn each_renamed_function_is_compared_with_the_one_it_is_most_like() {
    let rename = |text: &str, name: &str| text.replace("fn f", &format!("fn {name}"));
    let base = format!("{}{}", rename(TWO, "a"), rename(THREE, "b"));
    let change = format!("{}{}", rename(THREE, "c"), rename(TWO, "d"));
    check(&base, &change, &[]);
}

#[test]
fn a_renamed_file_keeps_its_functions() {
    let long = "fn x() { 1; }\nfn y() { 2; }\nfn z() { 3; }\nfn w() { 4; }\n";
    let long = format!("{long}{}", long.replace("fn ", "fn other_"));
    let base = format!("{TWO}{long}");
    let worse = format!("{THREE}{long}");
    let expected = ["sub/b.rs:1 branches worse 2>3"];
    let renamed = |text: &str| reported(&[("a.rs", &base)], &[("sub/b.rs", text)]);
    let none: [&str; 0] = [];
    assert_eq!(renamed(&base), none);
    assert_eq!(renamed(&worse), expected);
    assert_eq!(renamed(THREE), ["sub/b.rs:1 branches new 3"]);
    let only_case = reported(
        &[("a.rs", TWO)],
        &[("A.rs", "fn f() { if 1 {} if 2 {} if 3 {} }")],
    );
    assert_eq!(only_case, ["A.rs:1 branches worse 2>3"]);
}

#[test]
fn the_most_similar_file_is_the_origin() {
    let line = |n: usize| format!("fn l{n}() {{ {n}; }}\n");
    let lines = |range: std::ops::Range<usize>| range.map(line).collect::<String>();
    let near = format!("{TWO}{}", lines(0..20));
    let far = format!("{THREE}{}", lines(0..12));
    let change = format!("{THREE}{}", lines(0..20));
    let expected = ["c.rs:1 branches worse 2>3"];
    for base in [
        [("a.rs", &*far), ("b.rs", &*near)],
        [("a.rs", &*near), ("b.rs", &*far)],
    ] {
        assert_eq!(reported(&base, &[("c.rs", &change)]), expected);
    }
    assert_eq!(reported(&[("b.rs", &near)], &[("c.rs", &change)]), expected);
}

#[test]
fn a_group_of_copies_is_reported_once_where_the_change_is() {
    let copy = |name: &str, n: u32| format!("fn {name}() {{ copied({n}); }}\n");
    let one = copy("a", 1);
    let base = [("a.rs", &*one), ("z.rs", "")];
    let two = copy("b", 1);
    let expected = ["z.rs:1 copies new 2"];
    assert_eq!(reported(&base, &[("a.rs", &one), ("z.rs", &two)]), expected);

    let pair = [("a.rs", &*one), ("z.rs", &*two)];
    let none: [&str; 0] = [];
    assert_eq!(reported(&pair, &pair), none);
    let third = copy("c", 1);
    let three = [("a.rs", &*one), ("m.rs", &*third), ("z.rs", &*two)];
    let expected = ["m.rs:1 copies worse 2>3"];
    assert_eq!(reported(&pair, &three), expected);
    assert_eq!(reported(&three, &pair), none);

    let moved = [("a.rs", &*one), ("y.rs", &*two)];
    assert_eq!(reported(&pair, &moved), none);
    let same_text_copied = [("a.rs", &*one), ("b.rs", &*one)];
    let expected = ["b.rs:1 copies new 2"];
    assert_eq!(reported(&[("a.rs", &one)], &same_text_copied), expected);
}

#[test]
fn copies_that_change_together_are_not_new() {
    let copy = |name: &str, n: u32| format!("fn {name}() {{ copied({n}); }}\n");
    let before = format!("{}{}", copy("a", 1), copy("b", 1));
    let edited = format!("{}{}", copy("a", 2), copy("b", 2));
    check(&before, &edited, &[]);
    let more = format!("{edited}{}", copy("c", 2));
    check(&before, &more, &["a.rs:3 copies new 3"]);
    let apart = format!("{}{}", copy("a", 1), copy("b", 2));
    check(&apart, &edited, &["a.rs:1 copies new 2"]);
}

#[test]
fn unreadable_code_fails_where_there_is_more_of_it() {
    let broken = "fn f() {}\nfn ( {\n";
    check("fn f() {}\n", broken, &["a.rs:2 unreadable_code new 1"]);
    check(broken, broken, &[]);
    check(broken, "fn f() {}\n", &[]);
    check(broken, &format!("\n{broken}"), &[]);
    let more = format!("{broken}\nfn ) {{\n");
    let found = reported(&[("a.rs", broken)], &[("a.rs", &more)]);
    assert_eq!(found, ["a.rs:2 unreadable_code worse 1"]);
    let none: [&str; 0] = [];
    let renamed = reported(&[("a.rs", broken)], &[("b.rs", broken)]);
    assert_eq!(renamed, none);
}

#[test]
fn old_problems_of_code_that_becomes_readable_are_not_new() {
    let broken = format!("{TWO}fn ( {{\n");
    let base = Project::new(&[("a.rs", &broken)]);
    let has_branches = |project: &Project| {
        let mut findings = project.findings.iter();
        findings.any(|finding| finding.metric() == "branches")
    };
    let without = Project {
        findings: Vec::new(),
        ..base
    };
    let change = Project::new(&[("a.rs", TWO)]);
    assert!(has_branches(&change));
    assert!(compare(&without.analysis(), &change.analysis()).is_empty());
}

#[test]
fn matches_outside_functions_belong_to_their_file() {
    let one = "#[allow(a)]\nstruct A;\n";
    let two = "#[allow(a)]\nstruct A;\n#[allow(b)]\nstruct B;\n";
    check(one, two, &["a.rs:3 attributes new 1"]);
    check(two, one, &[]);
    check(one, &format!("struct C;\n{one}"), &[]);
}

#[test]
fn nothing_is_reported_without_a_change_or_files() {
    let none: [&str; 0] = [];
    assert_eq!(reported(&[], &[]), none);
    assert_eq!(reported(&[("a.rs", THREE)], &[]), none);
    let first_commit = reported(&[], &[("a.rs", THREE)]);
    assert_eq!(first_commit, ["a.rs:1 branches new 3"]);
}

#[test]
fn half_of_the_lines_make_a_renamed_file() {
    let line = |n: usize| format!("fn l{n}() {{ {n}; }}\n");
    let lines = |range: std::ops::Range<usize>| range.map(line).collect::<String>();
    let after = |same: usize| {
        let change = format!("{THREE}{}{}", lines(0..same), lines(50..50 + 5 - same));
        let base = format!("{TWO}{}", lines(0..5));
        reported(&[("a.rs", &base)], &[("b.rs", &change)])
    };
    // Four of the lines of the function are the same in both.
    assert_eq!(after(1), ["b.rs:1 branches worse 2>3"]);
    assert_eq!(after(0), ["b.rs:1 branches new 3"]);
    let moved_in = format!(
        "mod m {{\n{}}}\n{THREE}",
        lines(0..5).replace("fn", "    fn")
    );
    let base = format!("{}{}", TWO.replace("  if", "if"), lines(0..5));
    let found = reported(&[("a.rs", &base)], &[("b.rs", &moved_in)]);
    assert_eq!(found, ["b.rs:8 branches worse 2>3"]);
}

#[test]
fn a_file_with_the_same_text_is_a_better_origin_than_one_with_the_same_lines() {
    let (f, g) = ("fn f() { if 1 {} if 2 {} }\n", "fn g() {}\n");
    let (one, other) = (format!("{f}{g}"), format!("{g}{f}"));
    let base = [("a.rs", &*other), ("b.rs", &*one)];
    let project = Project::new(&base);
    let change = Project::new(&[("c.rs", &one)]);
    // Only the file that is not the origin has findings.
    let of_a = |finding: &&Finding| finding.file().as_str() == "a.rs";
    let findings: Vec<Finding> = project.findings.iter().filter(of_a).cloned().collect();
    let before = ComparedCode {
        blocks: &project.blocks,
        files: &project.files,
        findings: &findings,
    };
    assert!(compare(&before, &change.analysis()).is_empty());
}

#[test]
fn a_file_is_the_origin_of_one_file() {
    let long: String = (0..9).map(|n| format!("fn l{n}() {{ {n}; }}\n")).collect();
    let base = format!("{TWO}{long}");
    let edited = |n: u32| format!("{}{long}// {n}\n", TWO.replace("if b", &format!("if x{n}")));
    let (one, other) = (edited(1), edited(2));
    let found = reported(&[("a.rs", &base)], &[("b.rs", &one), ("c.rs", &other)]);
    assert_eq!(found, ["c.rs:1 branches new 2"]);
}

#[test]
fn unreadable_code_that_is_copied_is_new_in_the_copy() {
    let long: String = (0..9).map(|n| format!("fn l{n}() {{ {n}; }}\n")).collect();
    let broken = |n: u32| format!("// {n}\n{long}fn ( {{\n");
    let found = reported(
        &[("a.rs", &broken(0))],
        &[("b.rs", &broken(1)), ("c.rs", &broken(2))],
    );
    assert_eq!(found, ["c.rs:11 unreadable_code new 1"]);
}

#[test]
fn functions_with_the_same_name_are_told_apart_by_their_text() {
    let edited = TWO.replace("if b", "if x");
    let base = format!("{TWO}{THREE}");
    let change = format!("{edited}{TWO}{THREE}");
    check(&base, &change, &["a.rs:1 branches new 2"]);
}

#[test]
fn a_function_that_moved_excuses_no_other() {
    let g = TWO.replace("fn f", "fn g").replace("if b", "if x");
    let found = reported(&[("a.rs", TWO)], &[("a.rs", &g), ("b.rs", TWO)]);
    assert_eq!(found, ["a.rs:1 branches new 2"]);
}

#[test]
fn a_word_of_a_comment_that_becomes_code_is_not_the_same_text() {
    let comment = "fn f() {\n  // x stop\n}\n";
    let code = "fn f() {\n  // x\n  stop\n}\n";
    check(comment, code, &["a.rs:3 stops new 1"]);
}

#[test]
fn a_renamed_function_with_more_matches_is_new() {
    let one = "fn f() {\n  a; b; c; d;\n  stop(1);\n}\n";
    let two = "fn g() {\n  a; b; c; d;\n  stop(2);\n  stop(1);\n}\n";
    check(one, two, &["a.rs:3 stops new 1"]);
    check(two, one, &[]);
}

#[test]
fn regressions_are_in_the_order_of_the_findings() {
    let copy = "fn g() { copied(1); }\n";
    let stop = "fn h() {\n  stop(1);\n}\n";
    let broken = format!("{copy}{stop}{TWO}{}fn ( {{\n", copy.replace("fn g", "fn i"));
    let found = reported(&[], &[("b.rs", &broken), ("a.rs", THREE)]);
    let expected = [
        "a.rs:1 branches new 3",
        "b.rs:1 copies new 2",
        "b.rs:3 stops new 1",
        "b.rs:5 branches new 2",
        "b.rs:10 unreadable_code new 1",
    ];
    assert_eq!(found, expected);
}

#[test]
fn a_group_of_the_same_size_is_not_new_whoever_is_in_it() {
    let copy = |name: &str, n: u32| format!("fn {name}() {{ copied({n}); }}\n");
    let (a, b, c) = (copy("a", 1), copy("b", 1), copy("c", 1));
    let none: [&str; 0] = [];
    let found = reported(&[("a.rs", &a), ("b.rs", &b)], &[("a.rs", &a), ("z.rs", &c)]);
    assert_eq!(found, none);
}

#[test]
fn a_suppressed_member_still_counts() {
    let copy = |name: &str, n: u32| format!("fn {name}() {{ copied({n}); }}\n");
    let before = format!("{}{}", copy("a", 1), copy("b", 1));
    let base = Project::new(&[("a.rs", &before)]);
    let after = format!("{}{}{}", copy("a", 2), copy("b", 2), copy("c", 2));
    let mut change = Project::new(&[("a.rs", &after)]);
    change.findings.retain(|finding| finding.line() != 3);
    let found = compare(&base.analysis(), &change.analysis());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].finding().value(), 3.0);
}

#[test]
fn a_group_whose_new_member_is_suppressed_is_not_reported() {
    let copy = |name: &str| format!("fn {name}() {{ copied(1); }}\n");
    let base = Project::new(&[("a.rs", &copy("a")), ("b.rs", "")]);
    let mut change = Project::new(&[("a.rs", &copy("a")), ("b.rs", &copy("b"))]);
    change
        .findings
        .retain(|finding| finding.file().as_str() != "b.rs");
    assert!(compare(&base.analysis(), &change.analysis()).is_empty());
}

#[test]
fn a_group_that_no_change_touched_is_not_new() {
    let copy = |name: &str| format!("fn {name}() {{ copied(1); }}\n");
    let (a, b) = (copy("a"), copy("b"));
    let base = Project {
        findings: Vec::new(),
        blocks: BlockCounts::new([]),
        ..Project::new(&[("a.rs", &a), ("b.rs", &b)])
    };
    let change = Project::new(&[("a.rs", &a), ("b.rs", &format!("struct S;\n{b}"))]);
    assert!(compare(&base.analysis(), &change.analysis()).is_empty());
}

#[test]
fn copies_in_one_function_are_one_group() {
    let change = Project::new(&[("a.rs", "fn f() {}\n")]);
    let file = &change.files[0];
    let unit = functions(file).next().unwrap();
    let copy = |discriminator: &str| {
        let basics = FindingBasics::of(
            &Copies,
            file.location(unit),
            Severity::Warning,
            String::new(),
        );
        Finding::measured(basics, discriminator, 2.0, Some(2.0))
    };
    let findings = [copy("aa"), copy("aa#1")];
    let block = || ("aa".to_owned(), "aa".to_owned());
    let blocks = BlockCounts::new([block(), block()]);
    let after = ComparedCode {
        blocks: &blocks,
        files: &change.files,
        findings: &findings,
    };
    let base = Project::new(&[]);
    assert_eq!(compare(&base.analysis(), &after).len(), 1);
}

#[test]
fn swallowed_lines_are_unreadable_code_that_is_new() {
    let source = "fn f() { let x = 1 }\n\nfn g() {}\nstruct S;\n";
    let file = |swallowed: Option<usize>| {
        let mut parser = tree_sitter::Parser::new();
        let language = tree_sitter_rust::LANGUAGE.into();
        parser.set_language(&language).unwrap();
        let tree = parser.parse(source, None).unwrap();
        let parsed = ParsedFile::new(PathBuf::from("a.rs"), "rust", source.to_owned(), tree)
            .with_swallowed_lines(swallowed.into_iter().map(|line| line..=line).collect());
        let units = vec![Unit::file("crate::a".to_owned(), &parsed)];
        vec![AnalyzedFile::new(
            RepoPath::new("a.rs").unwrap(),
            parsed,
            units,
        )]
    };
    let project = |files: Vec<AnalyzedFile>| Project {
        blocks: BlockCounts::new([]),
        findings: run_metrics(&Registry::new(), &files),
        files,
    };
    let base = project(file(None));
    let change = project(file(Some(4)));
    let found = compare(&base.analysis(), &change.analysis());
    let lines: Vec<usize> = found.iter().map(|found| found.finding().line()).collect();
    assert_eq!(lines, [4]);
}

#[test]
fn the_result_does_not_depend_on_the_order_of_a_hash_map() {
    let rename = |name: &str| TWO.replace("fn f", &format!("fn {name}"));
    let change: String = ["p", "q", "r", "s", "t"].map(rename).concat();
    let first = reported(&[("a.rs", TWO)], &[("a.rs", &change)]);
    assert_eq!(first.len(), 4);
    for _ in 0..20 {
        assert_eq!(reported(&[("a.rs", TWO)], &[("a.rs", &change)]), first);
    }
}
