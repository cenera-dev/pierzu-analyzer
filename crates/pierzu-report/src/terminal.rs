//! The layout of the reports for people: findings grouped under their file, in aligned columns, then a summary of
//! labelled rows. The text always carries colour; the program that prints it removes the colour where it is not wanted.

use anstyle::{AnsiColor, Style};
use pierzu_core::{BEST_SCORE, Finding, Severity};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Write;

const GOOD: Style = AnsiColor::Green.on_default();
const POOR: Style = AnsiColor::Yellow.on_default();
const BAD: Style = AnsiColor::Red.on_default().bold();
const QUIET: Style = Style::new().dimmed();
const REVIEW: Style = AnsiColor::Magenta.on_default().bold();
const FILE: Style = Style::new().bold();

/// A health from this score up shows as good: the score that Pierzu's own code must keep.
const GOOD_HEALTH: u32 = 90;
/// A health below this score shows as bad.
const POOR_HEALTH: u32 = 50;

const SEPARATOR_WIDTH: usize = 40;

/// What one row of a file says: a finding, or a change that a person has to look at.
pub(crate) enum Label {
    Severity(Severity),
    Review,
}

impl Label {
    fn text(&self) -> &'static str {
        match self {
            Self::Severity(Severity::Error) => "error",
            Self::Severity(Severity::Warning) => "warning",
            Self::Severity(Severity::Info) => "info",
            Self::Review => "review",
        }
    }

    fn style(&self) -> Style {
        match self {
            Self::Severity(Severity::Error) => BAD,
            Self::Severity(Severity::Warning) => POOR,
            Self::Severity(Severity::Info) => QUIET,
            Self::Review => REVIEW,
        }
    }
}

/// One row under a file, with the lines that explain it below.
pub(crate) struct Entry {
    /// 1-based; 0 for the whole file.
    pub line: usize,
    pub label: Label,
    pub rule: String,
    pub unit: String,
    /// What a change did to it: `new` or `was 12`.
    pub change: Option<String>,
    pub message: String,
    pub hint: Option<&'static str>,
}

impl Entry {
    pub fn of(finding: &Finding) -> Self {
        Self {
            line: finding.line(),
            label: Label::Severity(finding.severity()),
            rule: finding.metric().to_owned(),
            unit: finding.unit().to_owned(),
            change: None,
            message: finding.message().to_owned(),
            hint: None,
        }
    }
}

/// The rows of one file; `health` only when it is below the best score.
pub(crate) struct FileGroup {
    pub file: String,
    pub health: Option<u32>,
    pub entries: Vec<Entry>,
}

/// The entries under their file, the files sorted by path; `health` gives the score of a file.
pub(crate) fn group_by_file<'a>(
    entries: impl IntoIterator<Item = (&'a str, Entry)>,
    health: impl Fn(&str) -> Option<u32>,
) -> Vec<FileGroup> {
    let mut per_file: BTreeMap<&str, Vec<Entry>> = BTreeMap::new();
    for (file, entry) in entries {
        per_file.entry(file).or_default().push(entry);
    }
    let group = |(file, entries)| FileGroup {
        file: String::from(file),
        health: health(file).filter(|score| *score < BEST_SCORE),
        entries,
    };
    per_file.into_iter().map(group).collect()
}

/// Every group sorted by line; rows of the same line keep their order.
pub(crate) fn write_groups(out: &mut String, mut groups: Vec<FileGroup>) {
    for group in &mut groups {
        group.entries.sort_by_key(|entry| entry.line);
    }
    let entries = || groups.iter().flat_map(|group| &group.entries);
    let last_line = entries().map(|entry| entry.line).max().unwrap_or(0);
    let widths = Widths {
        line: last_line.to_string().len(),
        label: entries()
            .map(|entry| entry.label.text().len())
            .max()
            .unwrap_or(0),
        rule: entries().map(|entry| entry.rule.len()).max().unwrap_or(0),
    };
    let indent = " ".repeat(widths.line + 4);
    for group in &groups {
        let _ = write!(out, "{FILE}{}{FILE:#}", printable(&group.file));
        if let Some(score) = group.health {
            let style = health_style(score);
            let _ = write!(out, "  health {style}{score}/{BEST_SCORE}{style:#}");
        }
        out.push('\n');
        for entry in &group.entries {
            write_entry(out, entry, &widths, &indent);
        }
        out.push('\n');
    }
}

struct Widths {
    line: usize,
    label: usize,
    rule: usize,
}

fn write_entry(out: &mut String, entry: &Entry, widths: &Widths, indent: &str) {
    let line: Cow<str> = match entry.line {
        0 => "-".into(),
        line => line.to_string().into(),
    };
    let style = entry.label.style();
    let _ = write!(
        out,
        "  {line:>line_width$}  {style}{label:<label_width$}{style:#}  {rule:<rule_width$}  {}",
        printable(&entry.unit),
        line_width = widths.line,
        label = entry.label.text(),
        label_width = widths.label,
        rule = entry.rule,
        rule_width = widths.rule,
    );
    if let Some(change) = &entry.change {
        let _ = write!(out, " ({})", printable(change));
    }
    out.truncate(out.trim_end_matches(' ').len());
    let _ = writeln!(out, "\n{indent}{}", printable(&entry.message));
    if let Some(hint) = entry.hint {
        let _ = writeln!(out, "{indent}{QUIET}hint: {hint}{QUIET:#}");
    }
}

/// `text` with each control character shown as `?`: a file name or a comment of the analyzed project must not move the
/// cursor, clear the screen or change the colour of the terminal.
fn printable(text: &str) -> Cow<'_, str> {
    if !text.chars().any(char::is_control) {
        return Cow::Borrowed(text);
    }
    let shown = |character: char| {
        if character.is_control() {
            '?'
        } else {
            character
        }
    };
    Cow::Owned(text.chars().map(shown).collect())
}

/// A label and its text; an empty label continues the row above.
pub(crate) struct Row {
    pub label: &'static str,
    pub text: String,
    style: Style,
}

impl Row {
    pub fn new(label: &'static str, text: impl Into<String>) -> Self {
        Self {
            label,
            text: text.into(),
            style: Style::new(),
        }
    }

    /// `96/100`, coloured by how good it is.
    pub fn health(score: u32) -> Self {
        Self {
            style: health_style(score),
            ..Self::new("health", format!("{score}/{BEST_SCORE}"))
        }
    }

    /// Red when `count` is above 0, green when it is 0.
    pub fn count(label: &'static str, count: usize, text: String) -> Self {
        Self {
            style: if count == 0 { GOOD } else { BAD },
            ..Self::new(label, text)
        }
    }
}

/// One row per line with the texts aligned, after a separator when findings come before.
pub(crate) fn write_summary(out: &mut String, rows: &[Row]) {
    if !out.is_empty() {
        let _ = writeln!(out, "{QUIET}{}{QUIET:#}", "-".repeat(SEPARATOR_WIDTH));
    }
    let width = rows.iter().map(|row| row.label.len()).max().unwrap_or(0);
    for Row { label, text, style } in rows {
        let _ = writeln!(out, "{label:<width$}  {style}{}{style:#}", printable(text));
    }
}

fn health_style(score: u32) -> Style {
    match score {
        score if score >= GOOD_HEALTH => GOOD,
        score if score >= POOR_HEALTH => POOR,
        _ => BAD,
    }
}

#[cfg(test)]
pub(crate) fn without_colour(text: &str) -> String {
    anstream::adapter::strip_str(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(line: usize, label: Label, unit: &str) -> Entry {
        Entry {
            line,
            label,
            rule: "nesting_depth".to_owned(),
            unit: unit.to_owned(),
            change: None,
            message: "nesting depth 5 (threshold 4)".to_owned(),
            hint: None,
        }
    }

    #[test]
    fn rows_are_sorted_by_line_and_aligned() {
        let group = FileGroup {
            file: "src/a.rs".to_owned(),
            health: Some(40),
            entries: vec![
                entry(120, Label::Severity(Severity::Info), "a::g"),
                entry(0, Label::Review, ""),
                entry(9, Label::Severity(Severity::Error), "a::f"),
            ],
        };
        let mut out = String::new();
        write_groups(&mut out, vec![group]);
        let expected = "src/a.rs  health 40/100\n\
                        \x20   -  review  nesting_depth\n\
                        \x20      nesting depth 5 (threshold 4)\n\
                        \x20   9  error   nesting_depth  a::f\n\
                        \x20      nesting depth 5 (threshold 4)\n\
                        \x20 120  info    nesting_depth  a::g\n\
                        \x20      nesting depth 5 (threshold 4)\n\n";
        assert_eq!(without_colour(&out), expected);
    }

    #[test]
    fn text_of_the_project_cannot_control_the_terminal() {
        let group = FileGroup {
            file: "src/\x1b[2Ja.rs".to_owned(),
            health: None,
            entries: vec![Entry {
                message: "a \x1b]0;title\x07 b\x7f".to_owned(),
                ..entry(1, Label::Review, "a::\x1bf")
            }],
        };
        let mut out = String::new();
        write_groups(&mut out, vec![group]);
        let plain = without_colour(&out);
        assert!(plain.starts_with("src/?[2Ja.rs\n"), "{plain:?}");
        assert!(plain.contains("a::?f\n"), "{plain:?}");
        assert!(plain.contains("a ?]0;title? b?\n"), "{plain:?}");
    }

    #[test]
    fn colour_follows_severity_and_health() {
        let group = FileGroup {
            file: "src/a.rs".to_owned(),
            health: Some(40),
            entries: vec![entry(9, Label::Severity(Severity::Error), "a::f")],
        };
        let mut out = String::new();
        write_groups(&mut out, vec![group]);
        assert!(out.contains(&format!("{BAD}40/100{BAD:#}")), "{out:?}");
        assert!(out.contains(&format!("{BAD}error{BAD:#}")), "{out:?}");
        let mut summary = String::new();
        write_summary(&mut summary, &[Row::health(90), Row::health(89)]);
        assert!(
            summary.contains(&format!("{GOOD}90/100{GOOD:#}")),
            "{summary:?}"
        );
        assert!(
            summary.contains(&format!("{POOR}89/100{POOR:#}")),
            "{summary:?}"
        );
    }

    #[test]
    fn summary_labels_are_aligned_and_apart_from_the_findings() {
        let rows = [
            Row::new("health", "96/100"),
            Row::new("export macros", "A_API"),
        ];
        let summary = "health         96/100\nexport macros  A_API\n";
        let mut out = String::new();
        write_summary(&mut out, &rows);
        assert_eq!(without_colour(&out), summary);
        let mut out = "findings\n".to_owned();
        write_summary(&mut out, &rows);
        let separator = "-".repeat(SEPARATOR_WIDTH);
        assert_eq!(
            without_colour(&out),
            format!("findings\n{separator}\n{summary}")
        );
    }
}
