mod units;

use crate::Language;
use crate::walk::next_outside_subtree;
use pierzu_core::{ParsedFile, Unit};

#[derive(Debug)]
pub struct Cpp;

impl Language for Cpp {
    fn name(&self) -> &'static str {
        "cpp"
    }

    /// Sources, headers, inline/template implementation files and C++20 module interfaces. `.h` is treated as
    /// C++: C++ projects use it for most headers, and the C++ grammar reads C headers too.
    fn extensions(&self) -> &'static [&'static str] {
        &[
            "cpp", "cc", "cxx", "c++", "hpp", "hh", "hxx", "h++", "h", "ipp", "inl", "tpp", "cppm",
            "ixx",
        ]
    }

    fn grammar(&self) -> tree_sitter::Language {
        tree_sitter_cpp::LANGUAGE.into()
    }

    fn function_units(&self, file: &ParsedFile) -> Vec<Unit> {
        units::function_units(file)
    }

    /// The MISSING `;` of a Catch2 / doctest test macro call before its block is not an error (spec C1).
    fn has_parse_errors(&self, file: &ParsedFile) -> bool {
        let root = file.tree().root_node();
        let mut cursor = root.walk();
        loop {
            let node = cursor.node();
            let accepted_missing = || {
                node.parent()
                    .and_then(|statement| statement.next_named_sibling())
                    .is_some_and(|block| units::is_block_test(block, file.source()))
            };
            if node.is_error() || (node.is_missing() && !accepted_missing()) {
                return true;
            }
            let entered = node.has_error() && cursor.goto_first_child();
            if !entered && !next_outside_subtree(&mut cursor, root) {
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_source;

    fn has_errors(source: &str) -> bool {
        let file = parse_source(&Cpp, "a.cpp".into(), source.to_string()).unwrap();
        Cpp.has_parse_errors(&file)
    }

    #[test]
    fn the_catch2_test_form_is_not_a_parse_error() {
        assert!(!has_errors(
            "TEST_CASE(\"a\", \"[t]\") { SECTION(\"s\") { REQUIRE(1); } }\n"
        ));
        assert!(!has_errors("namespace n { SCENARIO(\"x\") {} }\n"));
    }

    #[test]
    fn other_errors_still_count() {
        assert!(has_errors("void f() { g(1) }\n"));
        assert!(has_errors("not_a_test(\"a\") {}\n"));
        assert!(has_errors("TEST_CASE(\"a\") {}\nint main( {\n"));
    }
}
