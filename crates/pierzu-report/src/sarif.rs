//! SARIF 2.1.0, the format that GitHub code scanning reads.

use crate::comparison::what_changed;
use crate::{Analysis, ComparedReport, NeedsHuman};
use pierzu_core::{Finding, Regression, Severity};
use serde::Serialize;
use std::fmt::Write;

const SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";
const NEEDS_HUMAN_HELP: &str = "A person must look at this change and decide if it is correct.";
/// GitHub code scanning takes at most this many results in one run.
pub const SARIF_RESULT_LIMIT: usize = 25_000;

#[derive(Serialize)]
struct Log<'a> {
    #[serde(rename = "$schema")]
    schema: &'static str,
    version: &'static str,
    runs: [Run<'a>; 1],
}

#[derive(Serialize)]
struct Run<'a> {
    tool: Tool<'a>,
    results: Vec<SarifResult<'a>>,
}

#[derive(Serialize)]
struct Tool<'a> {
    driver: Driver<'a>,
}

#[derive(Serialize)]
struct Driver<'a> {
    name: &'static str,
    version: &'a str,
    rules: Vec<Rule>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    id: String,
    short_description: Text,
    #[serde(skip_serializing_if = "Option::is_none")]
    help: Option<Text>,
}

#[derive(Serialize)]
struct Text {
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifResult<'a> {
    rule_id: String,
    rule_index: usize,
    level: &'static str,
    message: Text,
    locations: [Place; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    partial_fingerprints: Option<Fingerprints<'a>>,
}

#[derive(Serialize)]
struct Fingerprints<'a> {
    #[serde(rename = "pierzu/v1")]
    pierzu: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Place {
    physical_location: PhysicalLocation,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PhysicalLocation {
    artifact_location: Artifact,
    region: Region,
}

/// A path from the repository root, which is how code scanning reads a relative URI.
#[derive(Serialize)]
struct Artifact {
    uri: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Region {
    start_line: usize,
}

/// Every finding of the analysis; the most severe ones when there are more than [`SARIF_RESULT_LIMIT`].
pub fn sarif(analysis: &Analysis) -> serde_json::Result<String> {
    let mut log = SarifLog::new(analysis.tool_version);
    for finding in most_severe(analysis.findings.iter(), |finding| finding.severity()) {
        log.add_finding(finding, None);
    }
    log.write()
}

/// The new and worse findings of a change, and each change that needs a person, which come first under the limit.
pub fn comparison_sarif(report: &ComparedReport) -> serde_json::Result<String> {
    let mut log = SarifLog::new(report.tool_version);
    for change in report.needs_human.iter().take(SARIF_RESULT_LIMIT) {
        log.add_needs_human(change);
    }
    let room = SARIF_RESULT_LIMIT.saturating_sub(log.results.len());
    let regressions = most_severe(report.regressions.iter(), |regression: &&Regression| {
        regression.finding().severity()
    });
    for regression in regressions.into_iter().take(room) {
        log.add_finding(regression.finding(), Some(what_changed(regression)));
    }
    log.write()
}

/// At most [`SARIF_RESULT_LIMIT`]: the most severe are kept, in their order.
fn most_severe<T>(items: impl Iterator<Item = T>, severity: impl Fn(&T) -> Severity) -> Vec<T> {
    let mut items: Vec<(usize, T)> = items.enumerate().collect();
    if items.len() > SARIF_RESULT_LIMIT {
        items.sort_by_key(|(_, item)| std::cmp::Reverse(severity(item)));
        items.truncate(SARIF_RESULT_LIMIT);
        items.sort_by_key(|(index, _)| *index);
    }
    items.into_iter().map(|(_, item)| item).collect()
}

/// The rules in the order that the results first use them.
struct SarifLog<'a> {
    tool_version: &'a str,
    rules: Vec<Rule>,
    results: Vec<SarifResult<'a>>,
}

impl<'a> SarifLog<'a> {
    fn new(tool_version: &'a str) -> Self {
        Self {
            tool_version,
            rules: Vec::new(),
            results: Vec::new(),
        }
    }

    /// A metric can have more than one hint, so the hint is in the message of each result, not in the rule.
    fn add_finding(&mut self, finding: &'a Finding, change: Option<String>) {
        let id = finding.metric();
        let rule_index = self.rule(id, || (title(id), None));
        let mut text = format!("{}: {}", finding.unit(), finding.message());
        if let Some(change) = change {
            let _ = write!(text, ", {change}");
        }
        if let Some(hint) = finding.hint() {
            let _ = write!(text, "\nHint: {hint}");
        }
        self.results.push(SarifResult {
            rule_id: id.to_owned(),
            rule_index,
            level: level(finding.severity()),
            message: Text { text },
            locations: [place(finding.file().as_str(), finding.line())],
            partial_fingerprints: Some(Fingerprints {
                pierzu: finding.fingerprint(),
            }),
        });
    }

    fn add_needs_human(&mut self, change: &NeedsHuman) {
        let id = format!("needs_human/{}", change.kind);
        let rule_index = self.rule(&id, || {
            let kind = change.kind.replace('_', " ");
            let description = format!("A change that a person has to look at: {kind}");
            (description, Some(NEEDS_HUMAN_HELP.to_owned()))
        });
        self.results.push(SarifResult {
            rule_id: id,
            rule_index,
            level: "error",
            message: Text {
                text: change.message.clone(),
            },
            locations: [place(&change.file, change.line)],
            partial_fingerprints: None,
        });
    }

    /// `describe` gives the description and the help of a rule that is not there yet.
    fn rule(&mut self, id: &str, describe: impl FnOnce() -> (String, Option<String>)) -> usize {
        if let Some(index) = self.rules.iter().position(|rule| rule.id == id) {
            return index;
        }
        let (description, help) = describe();
        self.rules.push(Rule {
            id: id.to_owned(),
            short_description: Text { text: description },
            help: help.map(|text| Text { text }),
        });
        self.rules.len() - 1
    }

    fn write(self) -> serde_json::Result<String> {
        let log = Log {
            schema: SCHEMA,
            version: "2.1.0",
            runs: [Run {
                tool: Tool {
                    driver: Driver {
                        name: "Pierzu",
                        version: self.tool_version,
                        rules: self.rules,
                    },
                },
                results: self.results,
            }],
        };
        crate::pretty_json(&log)
    }
}

/// `cyclomatic_complexity` -> `Cyclomatic complexity`.
fn title(id: &str) -> String {
    let words = id.replace('_', " ");
    let mut letters = words.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

fn level(severity: Severity) -> &'static str {
    match severity {
        Severity::Info => "note",
        Severity::Warning => "warning",
        Severity::Error => "error",
    }
}

/// Code scanning needs a line: a change of the whole file (line 0) is shown on its first line.
fn place(path: &str, line: usize) -> Place {
    Place {
        physical_location: PhysicalLocation {
            artifact_location: Artifact { uri: uri_of(path) },
            region: Region {
                start_line: line.max(1),
            },
        },
    }
}

/// Percent-encodes every byte that is not unreserved in RFC 3986 (keeping `/`), so that `#`, `%`, `?`, `:`, spaces and
/// non-ASCII names stay part of the path.
fn uri_of(path: &str) -> String {
    let mut uri = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/') {
            uri.push(char::from(byte));
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;

    #[test]
    fn shape_is_stable() {
        let findings = [
            sample::finding("src/a.rs", 3, 12.0, Severity::Warning).with_hint("Split it."),
            sample::finding("src/b.rs", 9, 11.0, Severity::Info),
        ];
        let health = sample::health(&findings);
        insta::assert_snapshot!(sarif(&sample::analysis(&findings, &health)).unwrap());
    }

    #[test]
    fn a_change_for_a_person_is_an_error_of_its_own_rule() {
        let needs_human = [
            NeedsHuman {
                kind: "pierzu_ignore",
                file: "src/a.rs".to_owned(),
                line: 4,
                message: "a `pierzu-ignore` comment more".to_owned(),
            },
            NeedsHuman {
                kind: "configuration",
                file: "pierzu.toml".to_owned(),
                line: 0,
                message: "it is new".to_owned(),
            },
        ];
        let report = ComparedReport {
            tool_version: "0.0.0-test",
            reference: "main",
            base: "0123456789abcdef",
            regressions: &[],
            needs_human: &needs_human,
            measured: &crate::sample::ALL_MEASURED,
            configuration: &crate::sample::NO_CONFIGURATION,
        };
        let log: serde_json::Value =
            serde_json::from_str(&comparison_sarif(&report).unwrap()).unwrap();
        let run = &log["runs"][0];
        let rule = &run["tool"]["driver"]["rules"][0]["id"];
        assert_eq!(rule, "needs_human/pierzu_ignore");
        assert_eq!(run["results"][0]["level"], "error");
        assert_eq!(run["results"][1]["ruleIndex"], 1);
        let whole_file = &run["results"][1]["locations"][0]["physicalLocation"];
        assert_eq!(whole_file["region"]["startLine"], 1);
    }

    #[test]
    fn a_rule_is_written_once_and_each_result_has_its_own_hint() {
        let findings = [
            sample::finding("src/a.rs", 3, 12.0, Severity::Warning).with_hint("One way."),
            sample::finding("src/b.rs", 9, 11.0, Severity::Error).with_hint("Another way."),
        ];
        let health = sample::health(&findings);
        let text = sarif(&sample::analysis(&findings, &health)).unwrap();
        let log: serde_json::Value = serde_json::from_str(&text).unwrap();
        let run = &log["runs"][0];
        assert_eq!(run["tool"]["driver"]["rules"].as_array().unwrap().len(), 1);
        assert_eq!(run["results"][1]["ruleIndex"], 0);
        assert_eq!(run["results"][1]["level"], "error");
        let message = run["results"][1]["message"]["text"].as_str().unwrap();
        assert!(message.ends_with("\nHint: Another way."), "{message}");
    }

    #[test]
    fn a_path_is_a_uri() {
        let cases = [
            ("src/a#b.rs", "src/a%23b.rs"),
            ("100%.rs", "100%25.rs"),
            ("my dir/a.rs", "my%20dir/a.rs"),
            ("a:b.rs", "a%3Ab.rs"),
            ("ñ.rs", "%C3%B1.rs"),
            ("x?.rs", "x%3F.rs"),
        ];
        for (path, uri) in cases {
            assert_eq!(uri_of(path), uri, "{path}");
        }
    }

    #[test]
    fn above_the_limit_the_most_severe_are_kept_in_their_order() {
        let mut severities = vec![Severity::Info; SARIF_RESULT_LIMIT];
        severities.insert(3, Severity::Error);
        severities.push(Severity::Warning);
        let kept = most_severe(severities.iter().copied().enumerate(), |(_, severity)| {
            *severity
        });
        assert_eq!(kept.len(), SARIF_RESULT_LIMIT);
        assert_eq!(kept[3], (3, Severity::Error));
        let last = (SARIF_RESULT_LIMIT + 1, Severity::Warning);
        assert_eq!(kept.last(), Some(&last));
    }
}
