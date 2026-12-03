//! What the reports say about the code that Pierzu did not measure, and what `pierzu.toml` changes.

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
    /// The share in tenths of a percent, rounded down, so that it never shows 100% while a line was not measured.
    fn tenths_of_a_percent(&self) -> usize {
        if self.lines == 0 {
            return 1000;
        }
        self.measured_lines * 1000 / self.lines
    }

    /// `96.4%`, or `100%` when every line was measured.
    pub fn share_text(&self) -> String {
        match self.tenths_of_a_percent() {
            1000 => "100%".to_owned(),
            tenths => format!("{}.{}%", tenths / 10, tenths % 10),
        }
    }

    /// The share as a number for JSON, with one decimal.
    pub fn share(&self) -> f64 {
        f64::from(u32::try_from(self.tenths_of_a_percent()).unwrap_or(1000)) / 10.0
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

/// `measured 96.4% of the code lines (12 of 331 not read)`, then the export macros found and what `pierzu.toml` changes,
/// when there are some.
pub(crate) fn write_coverage(
    out: &mut String,
    measured: &Measured,
    export_macros: &[String],
    configuration: &ConfigurationEffect,
) {
    let not_read = measured.lines.saturating_sub(measured.measured_lines);
    let _ = write!(out, "measured {} of the code lines", measured.share_text());
    if not_read > 0 {
        let _ = write!(out, " ({not_read} of {} not read)", measured.lines);
    }
    out.push('\n');
    if !export_macros.is_empty() {
        let _ = writeln!(out, "export macros found: {}", export_macros.join(", "));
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
        let _ = writeln!(out, "set by pierzu.toml: {}", parts.join("; "));
    }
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

    #[test]
    fn the_configuration_line_says_only_what_pierzu_toml_changes() {
        let mut out = String::new();
        write_coverage(
            &mut out,
            &measured(319, 331),
            &[],
            &ConfigurationEffect::default(),
        );
        assert_eq!(
            out,
            "measured 96.3% of the code lines (12 of 331 not read)\n"
        );
        let configuration = ConfigurationEffect {
            switched_off: vec!["nesting_depth".to_owned()],
            allowed_in_some_files: vec!["panicking_shortcuts".to_owned()],
            ignored: 1,
        };
        let mut out = String::new();
        let found = ["LLOSORIO_API".to_owned(), "SELLA_API".to_owned()];
        write_coverage(&mut out, &measured(5, 5), &found, &configuration);
        let expected = "measured 100% of the code lines\n\
                        export macros found: LLOSORIO_API, SELLA_API\n\
                        set by pierzu.toml: nesting_depth switched off; panicking_shortcuts allowed in some files; \
                        1 file or folder ignored\n";
        assert_eq!(out, expected);
    }
}
