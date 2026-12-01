use crate::ParsedFile;
use std::collections::HashMap;
use std::ops::Range;
use tree_sitter::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    File,
    Function,
}

/// Something metrics measure: a whole file or one function. Units own their data (no tree nodes), so they can
/// outlive the parse; `node_bytes` finds the node again in the file's tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub kind: UnitKind,
    /// File unit: chosen by the language (Rust: module path, C++: file name). Function: the qualified name.
    pub name: String,
    /// 1-based, inclusive.
    pub start_line: usize,
    pub end_line: usize,
    /// The line a finding points at: the function's name (the first line for a file).
    pub name_line: usize,
    /// The unit's span: for a function from its first attribute or `template` line.
    pub bytes: Range<usize>,
    /// The function node's own range, which finds the node again (`descendant_for_byte_range`); the root node's
    /// range for a file.
    pub node_bytes: Range<usize>,
    /// Inside test code; metrics skip it unless they say otherwise.
    pub is_test: bool,
}

impl Unit {
    pub fn file(name: String, file: &ParsedFile) -> Self {
        Self {
            kind: UnitKind::File,
            name,
            start_line: 1,
            end_line: file.source().lines().count().max(1),
            name_line: 1,
            bytes: 0..file.source().len(),
            node_bytes: file.tree().root_node().byte_range(),
            is_test: false,
        }
    }

    /// Spans from `first` (the first attribute or `template` line) to the end of `function`.
    pub fn function(name: String, first: Node, function: Node, name_node: Node) -> Self {
        Self {
            kind: UnitKind::Function,
            name,
            start_line: first.start_position().row + 1,
            end_line: function.end_position().row + 1,
            name_line: name_node.start_position().row + 1,
            bytes: first.start_byte()..function.end_byte(),
            node_bytes: function.byte_range(),
            is_test: false,
        }
    }
}

/// Gives repeated names a `#2`, `#3`... suffix in source order (`units` must be in source order), so every unit
/// of a file has a distinct name: e.g. two `impl` blocks with the same method under different `cfg`s, or C++
/// overloads.
pub fn number_duplicate_names(units: &mut [Unit]) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for unit in units {
        let count = seen.entry(unit.name.clone()).or_default();
        *count += 1;
        if *count > 1 {
            unit.name = format!("{}#{count}", unit.name);
        }
    }
}

/// The name that [`number_duplicate_names`] got: the number says only where a unit is among those with its name.
pub(crate) fn without_number(name: &str) -> &str {
    match name.rsplit_once('#') {
        Some((name, number)) if number.parse::<usize>().is_ok() => name,
        _ => name,
    }
}

/// Marks as test code every unit that lies entirely inside one of `tests` (byte ranges).
pub fn mark_test_units(units: &mut [Unit], tests: &[Range<usize>]) {
    for unit in units {
        unit.is_test = tests
            .iter()
            .any(|test| test.start <= unit.bytes.start && unit.bytes.end <= test.end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Unit {
        Unit {
            kind: UnitKind::Function,
            name: name.to_string(),
            start_line: 1,
            end_line: 1,
            name_line: 1,
            bytes: 0..0,
            node_bytes: 0..0,
            is_test: false,
        }
    }

    #[test]
    fn repeated_names_get_numbered_in_order() {
        let mut units = vec![named("a::f"), named("a::g"), named("a::f"), named("a::f")];
        number_duplicate_names(&mut units);
        let names: Vec<_> = units.iter().map(|unit| unit.name.as_str()).collect();
        assert_eq!(names, ["a::f", "a::g", "a::f#2", "a::f#3"]);
    }
}
