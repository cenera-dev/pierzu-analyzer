#![allow(clippy::unwrap_used)]

use pierzu_core::{
    AnalyzedFile, Ctx, Finding, Location, Metric, MetricConfig, PARSE_ERROR, ParsedFile, Registry,
    RepoPath, Scope, Severity, Thresholds, Unit, UnitKind, run_metrics,
};
use std::path::PathBuf;

/// Parses `source` as Rust and takes every top-level `function_item` as a function unit named after its file.
fn analyzed(path: &str, source: &str) -> AnalyzedFile {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse(source, None).unwrap();
    let parsed = ParsedFile::new(PathBuf::from(path), "rust", source.to_owned(), tree);
    let mut units = vec![Unit::file(format!("file:{path}"), &parsed)];
    units.extend(function_units(&parsed));
    AnalyzedFile::new(RepoPath::new(path).unwrap(), parsed, units)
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
}

impl Metric for Probe {
    fn id(&self) -> &'static str {
        self.id
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        self.scope
    }

    fn default_config(&self) -> MetricConfig {
        MetricConfig {
            thresholds: Some(Thresholds {
                warn: 3.0,
                error: 7.0,
            }),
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
            self.id,
            1,
            location,
            "",
            1.0,
            None,
            Severity::Info,
            message,
        )]
    }
}

fn registry(probes: &[(&'static str, Scope)]) -> Registry {
    let mut registry = Registry::new();
    for &(id, scope) in probes {
        registry.register(Box::new(Probe { id, scope }));
    }
    registry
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
                "{PARSE_ERROR} file:a.rs a.rs:3 code the parser cannot read (first at line 3); units containing it \
                 were not measured"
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
