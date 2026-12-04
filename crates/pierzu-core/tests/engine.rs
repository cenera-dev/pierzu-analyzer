// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_core::{
    AnalyzedFile, Ctx, Finding, FindingBasics, Location, Metric, MetricConfig, PARSE_ERROR,
    ParsedFile, Registry, RepoPath, Scope, Severity, TestCode, Thresholds, Unit, UnitKind,
    run_metrics,
};
use std::ops::Range;
use std::path::PathBuf;

/// Parses `source` as Rust and takes every top-level `function_item` as a function unit named after its file.
fn analyzed(path: &str, source: &str) -> AnalyzedFile {
    with_tests(path, source, Vec::new())
}

/// [`analyzed`], with `tests` as its test code.
fn with_tests(path: &str, source: &str, tests: Vec<Range<usize>>) -> AnalyzedFile {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse(source, None).unwrap();
    let parsed = ParsedFile::new(PathBuf::from(path), "rust", source.to_owned(), tree);
    let mut units = vec![Unit::file(format!("file:{path}"), &parsed)];
    units.extend(function_units(&parsed));
    AnalyzedFile::new(RepoPath::new(path).unwrap(), parsed, units).with_test_ranges(tests)
}

/// The byte range of `part` in `source`, from its start to the end of the file.
fn from(source: &str, part: &str) -> Range<usize> {
    source.find(part).unwrap()..source.len()
}

fn function_units(parsed: &ParsedFile) -> Vec<Unit> {
    let root = parsed.tree().root_node();
    let mut cursor = root.walk();
    root.children(&mut cursor)
        .filter(|node| node.kind() == "function_item")
        .map(|node| {
            let name = node.child_by_field_name("name").unwrap();
            let text = &parsed.source()[name.byte_range()];
            Unit::function(text.to_owned(), node, node, name)
        })
        .collect()
}

/// Reports what it was given: one Info per call, its unit (or `-`) and how many files it saw.
struct Probe {
    id: &'static str,
    scope: Scope,
    test_code: TestCode,
}

impl Metric for Probe {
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
        self.scope
    }

    fn test_code(&self) -> TestCode {
        self.test_code
    }

    fn default_config(&self) -> MetricConfig {
        MetricConfig {
            thresholds: Some(Thresholds {
                warn: 3.0,
                error: 7.0,
            }),
            ..MetricConfig::default()
        }
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let location = match (ctx.file, ctx.unit) {
            (Some(file), Some(unit)) => file.location(unit),
            (Some(file), None) => file.location(file.file_unit().unwrap()),
            (None, _) => {
                let first = &ctx.all_files[0];
                Location {
                    unit: "-".to_owned(),
                    ..first.location(first.file_unit().unwrap())
                }
            }
        };
        let message = format!(
            "files={} warn={}",
            ctx.all_files.len(),
            ctx.config.thresholds.unwrap().warn
        );
        vec![Finding::measured(
            FindingBasics {
                metric: self.id,
                metric_version: 1,
                location,
                severity: Severity::Info,
                message,
            },
            "",
            1.0,
            None,
        )]
    }
}

fn registry(probes: &[(&'static str, Scope)]) -> Registry {
    registry_reading(
        probes
            .iter()
            .map(|&(id, scope)| (id, scope, TestCode::Exclude)),
    )
}

fn registry_reading(probes: impl IntoIterator<Item = (&'static str, Scope, TestCode)>) -> Registry {
    let mut registry = Registry::new();
    for (id, scope, test_code) in probes {
        registry.register(Box::new(Probe {
            id,
            scope,
            test_code,
        }));
    }
    registry
}

/// A per-file metric with one finding on every line of the file.
struct EveryLine {
    id: &'static str,
    test_code: TestCode,
}

impl Metric for EveryLine {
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
        Scope::PerFile
    }

    fn test_code(&self) -> TestCode {
        self.test_code
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let file = ctx.file.unwrap();
        let lines = file.parsed().source().lines().count();
        (1..=lines)
            .map(|line| {
                let location = Location {
                    line,
                    ..file.location(file.file_unit().unwrap())
                };
                Finding::measured(
                    FindingBasics {
                        metric: self.id,
                        metric_version: 1,
                        location,
                        severity: Severity::Info,
                        message: String::new(),
                    },
                    "",
                    1.0,
                    None,
                )
            })
            .collect()
    }
}

/// `file:line metric` per finding.
fn lines(findings: &[Finding]) -> Vec<String> {
    findings
        .iter()
        .map(|f| format!("{}:{} {}", f.file(), f.line(), f.metric()))
        .collect()
}

/// `metric unit file:line message` per finding.
fn render(findings: &[Finding]) -> Vec<String> {
    findings
        .iter()
        .map(|f| {
            format!(
                "{} {} {}:{} {}",
                f.metric(),
                f.unit(),
                f.file(),
                f.line(),
                f.message()
            )
        })
        .collect()
}

#[test]
fn every_scope_gets_its_inputs() {
    let files = [
        analyzed("b.rs", "fn one() {}\n\nfn two() {}\n"),
        analyzed("a.rs", "\nfn three() {}\n"),
    ];
    let registry = registry(&[
        ("U", Scope::PerUnit),
        ("F", Scope::PerFile),
        ("X", Scope::CrossFile),
    ]);
    assert_eq!(
        render(&run_metrics(&registry, &files)),
        [
            "F file:a.rs a.rs:1 files=2 warn=3",
            "U file:a.rs a.rs:1 files=2 warn=3",
            "U three a.rs:2 files=2 warn=3",
            "F file:b.rs b.rs:1 files=2 warn=3",
            "U file:b.rs b.rs:1 files=2 warn=3",
            "U one b.rs:1 files=2 warn=3",
            "X - b.rs:1 files=2 warn=3",
            "U two b.rs:3 files=2 warn=3",
        ]
    );
}

#[test]
fn units_with_parse_errors_are_skipped_and_reported_once_per_file() {
    let files = [analyzed(
        "a.rs",
        "fn fine() {}\n\nfn broken( {\n}\n\nfn missing() { let x = 1 }\n",
    )];
    assert!(files[0].parsed().has_parse_errors());
    let units: Vec<_> = files[0].units().iter().map(|u| u.name.as_str()).collect();
    assert!(units.contains(&"fine"), "{units:?}");

    let findings = run_metrics(
        &registry(&[("U", Scope::PerUnit), ("F", Scope::PerFile)]),
        &files,
    );
    assert_eq!(
        render(&findings),
        [
            "U fine a.rs:1 files=1 warn=3",
            format!(
                "{PARSE_ERROR} file:a.rs a.rs:3 code the parser cannot read (first at line 3); Pierzu did not measure all the code around it"
            )
            .as_str(),
        ]
    );
    assert_eq!(findings[1].severity(), Severity::Info);
}

#[test]
fn missing_nodes_count_as_parse_errors() {
    let file = analyzed("a.rs", "fn f() { let x = 1 }\n");
    assert!(file.parsed().has_parse_errors());
    let findings = run_metrics(&registry(&[("U", Scope::PerUnit)]), &[file]);
    assert_eq!(render(&findings).len(), 1);
    assert_eq!(findings[0].metric(), PARSE_ERROR);
}

#[test]
fn output_does_not_depend_on_input_order() {
    let sources = [
        ("z.rs", "fn a() {}\nfn b() {}\n"),
        ("m/x.rs", "fn c() {}\n"),
        ("a.rs", "fn d() {}\n"),
    ];
    let registry = registry(&[("V", Scope::PerUnit), ("U", Scope::PerUnit)]);
    let forward: Vec<_> = sources.iter().map(|(p, s)| analyzed(p, s)).collect();
    let backward: Vec<_> = sources.iter().rev().map(|(p, s)| analyzed(p, s)).collect();
    let expected = render(&run_metrics(&registry, &forward));
    assert_eq!(render(&run_metrics(&registry, &backward)), expected);
    let files: Vec<_> = expected
        .iter()
        .map(|line| line.split(' ').nth(2).unwrap().to_owned())
        .collect();
    let mut sorted = files.clone();
    sorted.sort();
    assert_eq!(files, sorted);
    assert_eq!(
        expected[..3],
        [
            "U d a.rs:1 files=3 warn=3",
            "U file:a.rs a.rs:1 files=3 warn=3",
            "V d a.rs:1 files=3 warn=3",
        ]
    );
}

#[test]
fn file_units_are_the_root_node_even_when_one_item_spans_the_file() {
    let file = analyzed("a.rs", "fn f() {}");
    let file_unit = file.file_unit().unwrap();
    assert_eq!(file_unit.kind, UnitKind::File);
    assert_eq!(file.node(file_unit).kind(), "source_file");
    let function = &file.units()[1];
    assert_eq!(file.node(function).kind(), "function_item");
}

#[test]
fn per_unit_metrics_get_the_units_their_test_code_accepts() {
    let source = "fn prod() {}\n#[test]\nfn check() {}\n";
    let files = [with_tests("a.rs", source, vec![from(source, "#[test]")])];
    let registry = registry_reading([
        ("E", Scope::PerUnit, TestCode::Exclude),
        ("I", Scope::PerUnit, TestCode::Include),
        ("O", Scope::PerUnit, TestCode::Only),
    ]);
    assert_eq!(
        render(&run_metrics(&registry, &files)),
        [
            "E file:a.rs a.rs:1 files=1 warn=3",
            "E prod a.rs:1 files=1 warn=3",
            "I file:a.rs a.rs:1 files=1 warn=3",
            "I prod a.rs:1 files=1 warn=3",
            "I check a.rs:3 files=1 warn=3",
            "O check a.rs:3 files=1 warn=3",
        ]
    );
}

#[test]
fn a_test_file_is_left_out_unless_the_metric_reads_test_code() {
    let source = "fn check() {}\n";
    let whole_file = 0..source.len();
    let files = [with_tests("t.rs", source, vec![whole_file])];
    let registry = registry_reading([
        ("E", Scope::PerFile, TestCode::Exclude),
        ("I", Scope::PerFile, TestCode::Include),
        ("O", Scope::PerFile, TestCode::Only),
        ("U", Scope::PerUnit, TestCode::Exclude),
    ]);
    assert_eq!(
        render(&run_metrics(&registry, &files)),
        [
            "I file:t.rs t.rs:1 files=1 warn=3",
            "O file:t.rs t.rs:1 files=1 warn=3",
        ]
    );
}

#[test]
fn per_file_metrics_reading_only_test_code_keep_the_findings_on_its_lines() {
    let source = "fn a() {}\n#[cfg(test)]\nmod t {\n}\nfn b() {}\n";
    let tests = source.find("#[cfg").unwrap()..source.find("fn b").unwrap();
    let files = [
        with_tests("a.rs", source, vec![tests]),
        analyzed("b.rs", "fn c() {}\n"),
    ];
    let mut registry = Registry::new();
    for (id, test_code) in [("I", TestCode::Include), ("O", TestCode::Only)] {
        registry.register(Box::new(EveryLine { id, test_code }));
    }
    assert_eq!(
        lines(&run_metrics(&registry, &files)),
        [
            "a.rs:1 I", "a.rs:2 I", "a.rs:2 O", "a.rs:3 I", "a.rs:3 O", "a.rs:4 I", "a.rs:4 O",
            "a.rs:5 I", "b.rs:1 I",
        ]
    );
}

#[test]
fn a_registered_config_replaces_the_default() {
    let mut registry = Registry::new();
    let config = MetricConfig {
        thresholds: Some(Thresholds {
            warn: 5.0,
            error: 9.0,
        }),
        ..MetricConfig::default()
    };
    let probe = Probe {
        id: "U",
        scope: Scope::PerFile,
        test_code: TestCode::Exclude,
    };
    registry.register_with(Box::new(probe), config);
    let findings = run_metrics(&registry, &[analyzed("a.rs", "fn f() {}\n")]);
    assert_eq!(render(&findings), ["U file:a.rs a.rs:1 files=1 warn=5"]);
}
