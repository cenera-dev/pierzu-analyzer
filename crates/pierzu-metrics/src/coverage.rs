//! How much of the code Pierzu measured, by what the parser says it could not read.

use pierzu_core::{AnalyzedFile, CodeRegion, Unit, UnitKind};
use pierzu_lang::{CodeLines, language_named};
use std::iter::Sum;
use std::ops::Range;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Coverage {
    pub lines: usize,
    pub measured_lines: usize,
    pub functions: usize,
    pub measured_functions: usize,
}

impl Coverage {
    /// Test code counts too. A function that touches code the parser could not read is not measured as a whole;
    /// outside functions only the lines with such code are not.
    pub fn of(file: &AnalyzedFile) -> Self {
        let line_starts = line_starts(file.parsed().source());
        let mut measured = readable_lines(file, line_starts.len());
        let errors = error_ranges(file);
        let mut coverage = Self::default();
        // Outer functions come before the functions inside them, which decide about their own lines.
        let functions = file
            .units()
            .iter()
            .filter(|unit| unit.kind == UnitKind::Function);
        for function in functions {
            let is_measured = is_measured(file, function, &errors);
            coverage.functions += 1;
            coverage.measured_functions += usize::from(is_measured);
            let lines = if is_measured {
                own_lines(file, function)
            } else {
                function.start_line - 1..function.end_line
            };
            measured[lines].fill(is_measured);
        }
        coverage.count_lines(file, &line_starts, &measured);
        coverage
    }

    fn count_lines(&mut self, file: &AnalyzedFile, line_starts: &[usize], measured: &[bool]) {
        let parsed = file.parsed();
        let Some(language) = language_named(parsed.language()) else {
            return;
        };
        let end = parsed.source().len();
        let line_end = |index: usize| line_starts.get(index + 1).copied().unwrap_or(end);
        let not_measured = measured
            .iter()
            .enumerate()
            .filter(|&(_, &is_measured)| !is_measured)
            .map(|(index, _)| line_starts[index]..line_end(index));
        let code_lines = CodeLines::new(language, parsed);
        self.lines = code_lines.count(&CodeRegion::from(0..end));
        self.measured_lines = code_lines.count(&CodeRegion::new(0..end, not_measured));
    }
}

impl Sum for Coverage {
    fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
        all.fold(Self::default(), |total, one| Self {
            lines: total.lines + one.lines,
            measured_lines: total.measured_lines + one.measured_lines,
            functions: total.functions + one.functions,
            measured_functions: total.measured_functions + one.measured_functions,
        })
    }
}

/// Its attributes and its `template` line count too, although they are outside its node.
fn is_measured(file: &AnalyzedFile, function: &Unit, errors: &[Range<usize>]) -> bool {
    let header = function.bytes.start..function.node_bytes.start;
    let has_unreadable_header = || {
        errors.iter().any(|error| {
            let starts_inside = header.contains(&error.start);
            let ends_inside = header.start < error.end && error.end <= header.end;
            starts_inside || ends_inside
        })
    };
    file.is_readable(function)
        && (header.is_empty() || !has_unreadable_header())
        && !file
            .parsed()
            .has_swallowed_lines(&(function.start_line..=function.end_line))
}

fn error_ranges(file: &AnalyzedFile) -> Vec<Range<usize>> {
    let parsed = file.parsed();
    parsed
        .unaccepted_errors(parsed.tree().root_node())
        .map(|error| error.byte_range())
        .collect()
}

/// The indexes of the lines that hold nothing but `function`.
fn own_lines(file: &AnalyzedFile, function: &Unit) -> Range<usize> {
    let source = file.parsed().source();
    let is_blank = |text: Option<&str>| text.is_some_and(|text| text.trim().is_empty());
    let before = source.get(..function.bytes.start);
    let after = source.get(function.bytes.end..);
    let starts_line = is_blank(before.and_then(|text| text.rsplit('\n').next()));
    let ends_line = is_blank(after.and_then(|text| text.split('\n').next()));
    let first = function.start_line - usize::from(starts_line);
    let end = function.end_line - usize::from(!ends_line);
    first..end.max(first)
}

fn readable_lines(file: &AnalyzedFile, lines: usize) -> Vec<bool> {
    let parsed = file.parsed();
    (1..=lines)
        .map(|line| line..=line)
        .map(|line| !parsed.has_unreadable_lines(&line) && !parsed.has_swallowed_lines(&line))
        .collect()
}

fn line_starts(source: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(source.match_indices('\n').map(|(at, _)| at + 1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pierzu_core::RepoPath;
    use pierzu_lang::{Cpp, Language, Rust, parse_source};

    fn coverage_in(language: &dyn Language, source: &str) -> Coverage {
        let parsed = parse_source(language, "a".into(), source.to_owned()).unwrap();
        Coverage::of(&language.analyze(RepoPath::new("a").unwrap(), parsed))
    }

    fn coverage(source: &str) -> Coverage {
        coverage_in(&Rust, source)
    }

    fn expect(lines: [usize; 2], functions: [usize; 2]) -> Coverage {
        Coverage {
            measured_lines: lines[0],
            lines: lines[1],
            measured_functions: functions[0],
            functions: functions[1],
        }
    }

    #[test]
    fn readable_code_is_measured_in_full() {
        let source = "// comment\nfn a() {\n\n    b();\n}\nconst C: u8 = 1;";
        assert_eq!(coverage(source), expect([4, 4], [1, 1]));
        assert_eq!(coverage(""), expect([0, 0], [0, 0]));
    }

    #[test]
    fn a_function_with_unreadable_code_is_not_measured_as_a_whole() {
        let source = "fn a() {\n    let x = ;\n    b();\n}\nfn c() {\n    d();\n}\n";
        assert_eq!(coverage(source), expect([3, 7], [1, 2]));
    }

    #[test]
    fn a_readable_function_inside_an_unreadable_one_is_measured() {
        let source = "fn a() {\n    fn inner() {\n        b();\n    }\n    let x = ;\n}\n";
        assert_eq!(coverage(source), expect([3, 6], [1, 2]));
    }

    #[test]
    fn outside_functions_only_the_unreadable_lines_are_not_measured() {
        let source = "const A: u8 = ;\nconst B: u8 = 1;\nfn c() {}\n";
        assert_eq!(coverage(source), expect([2, 3], [1, 1]));
    }

    #[test]
    fn a_line_shared_with_unreadable_code_is_not_measured() {
        for (source, functions) in [
            ("fn a() { let x = ; } fn b() {}\n", [1, 2]),
            ("fn b() {} fn a() { let x = ; }\n", [1, 2]),
            ("const A: u8 = ; fn c() {}\n", [1, 1]),
            ("fn a() { fn i() {} let x = ; }\n", [1, 2]),
            ("fn c() {} const A: u8 = ;\n", [1, 1]),
        ] {
            assert_eq!(coverage(source), expect([0, 1], functions), "{source}");
        }
    }

    #[test]
    fn a_function_after_an_unreadable_template_line_is_not_measured() {
        let source = "template <typename T = @>\nvoid a() {\n    b();\n}\nvoid c() {\n}\n";
        let found = coverage_in(&Cpp, source);
        assert_eq!(found, expect([2, 6], [1, 2]));
    }

    #[test]
    fn readable_functions_inside_an_error_are_measured_with_or_without_attributes() {
        let source = "mod m {\n#[inline]\nfn a() {\n}\nfn b() {\n}\nfn absorbed() {\n}\n) ( {\n";
        let found = coverage(source);
        assert_eq!((found.measured_functions, found.functions), (2, 2));
    }

    #[test]
    fn test_code_counts() {
        let source = "#[test]\nfn a() {\n    let x = ;\n}\n";
        assert_eq!(coverage(source).functions, 1);
        assert_eq!(coverage(source).measured_functions, 0);
    }
}
