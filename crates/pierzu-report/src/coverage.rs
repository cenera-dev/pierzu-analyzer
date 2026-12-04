//! What the reports say about the code that Pierzu did not measure, and what `pierzu.toml` changes.

use crate::RoundedDownPercent;
use crate::terminal::Row;
use pierzu_core::RepoPath;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write;

/// The code lines of the analyzed files, and those that Pierzu measured.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Measured {
    pub lines: usize,
    pub measured_lines: usize,
    pub per_file: BTreeMap<RepoPath, FileMeasured>,
}

/// Test code included, unlike a file's lines of code in its health.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileMeasured {
    pub lines: usize,
    pub measured_lines: usize,
}

impl Measured {
    fn rounded_share(&self) -> RoundedDownPercent {
        RoundedDownPercent::of(self.measured_lines, self.lines, 1)
    }

    /// `96.4%`, or `100%` when every line was measured.
    pub fn share_text(&self) -> String {
        let share = self.rounded_share();
        if share.is_all() {
            "100%".to_owned()
        } else {
            share.to_string()
        }
    }

    /// The share as a number for JSON, with one decimal.
    pub fn share(&self) -> f64 {
        self.rounded_share().value()
    }

    /// Exactly, not rounded: whether less than `minimum` percent of the lines was measured.
    pub fn is_below(&self, minimum: u32) -> bool {
        self.measured_lines * 100
            < usize::try_from(minimum)
                .unwrap_or(usize::MAX)
                .saturating_mul(self.lines)
    }
}

/// What `pierzu.toml` changes in the result. `ignored_macros` is not here: it makes code readable and hides nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ConfigurationEffect {
    pub switched_off: Vec<String>,
    pub allowed_in_some_files: Vec<String>,
    /// Files and folders that `ignore` skipped; an ignored folder counts once.
    pub ignored: usize,
}

/// The `measured` row, then the export macros found and what `pierzu.toml` changes, when there are some.
pub(crate) fn coverage_rows(
    measured: &Measured,
    export_macros: &[String],
    configuration: &ConfigurationEffect,
) -> Vec<Row> {
    let not_read = measured.lines.saturating_sub(measured.measured_lines);
    let mut share = format!("{} of the code lines", measured.share_text());
    if not_read > 0 {
        let _ = write!(share, " ({not_read} of {} not read)", measured.lines);
    }
    let mut rows = vec![Row::new("measured", share)];
    if !export_macros.is_empty() {
        rows.push(Row::new("export macros", export_macros.join(", ")));
    }
    let mut parts = Vec::new();
    if !configuration.switched_off.is_empty() {
        parts.push(format!(
            "{} switched off",
            configuration.switched_off.join(", ")
        ));
    }
    if !configuration.allowed_in_some_files.is_empty() {
        parts.push(format!(
            "{} allowed in some files",
            configuration.allowed_in_some_files.join(", ")
        ));
    }
    match configuration.ignored {
        0 => {}
        1 => parts.push("1 file or folder ignored".to_owned()),
        ignored => parts.push(format!("{ignored} files or folders ignored")),
    }
    if !parts.is_empty() {
        rows.push(Row::new("pierzu.toml", parts.join("; ")));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(measured_lines: usize, lines: usize) -> Measured {
        Measured {
            lines,
            measured_lines,
            per_file: BTreeMap::new(),
        }
    }

    #[test]
    fn the_share_is_never_rounded_up_to_all() {
        assert_eq!(measured(319, 331).share_text(), "96.3%");
        assert_eq!(measured(9999, 10000).share_text(), "99.9%");
        assert_eq!(measured(5, 5).share_text(), "100%");
        assert_eq!(measured(0, 0).share_text(), "100%");
        assert_eq!(measured(319, 331).share(), 96.3);
    }

    #[test]
    fn the_minimum_is_compared_exactly() {
        assert!(!measured(98, 100).is_below(98));
        assert!(measured(97, 100).is_below(98));
        assert!(measured(9799, 10000).is_below(98));
        assert!(!measured(0, 0).is_below(100));
    }

    fn texts(rows: &[Row]) -> Vec<(&str, &str)> {
        rows.iter()
            .map(|row| (row.label, row.text.as_str()))
            .collect()
    }

    #[test]
    fn the_configuration_row_says_only_what_pierzu_toml_changes() {
        let rows = coverage_rows(&measured(319, 331), &[], &ConfigurationEffect::default());
        assert_eq!(
            texts(&rows),
            [("measured", "96.3% of the code lines (12 of 331 not read)")]
        );
        let configuration = ConfigurationEffect {
            switched_off: vec!["nesting_depth".to_owned()],
            allowed_in_some_files: vec!["panicking_shortcuts".to_owned()],
            ignored: 1,
        };
        let found = ["LLOSORIO_API".to_owned(), "SELLA_API".to_owned()];
        let rows = coverage_rows(&measured(5, 5), &found, &configuration);
        assert_eq!(
            texts(&rows),
            [
                ("measured", "100% of the code lines"),
                ("export macros", "LLOSORIO_API, SELLA_API"),
                (
                    "pierzu.toml",
                    "nesting_depth switched off; panicking_shortcuts allowed in some files; 1 file or folder ignored"
                ),
            ]
        );
    }
}
