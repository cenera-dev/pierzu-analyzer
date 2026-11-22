pub mod c;
pub mod functions;
pub mod parameters;

use tree_sitter::{Parser, Tree};

pub fn parse_c(source: &str) -> Tree {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c::LANGUAGE.into())
        .expect("failed to load C grammar");
    parser.parse(source, None).expect("parsing failed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_c_without_errors() {
        let src = "int x = 1;";
        let tree = parse_c(src);
        assert!(!tree.root_node().has_error());
        assert_eq!(tree.root_node().kind(), "translation_unit");
    }

    #[test]
    fn detects_syntax_errors() {
        let src = "int x =;";
        let tree = parse_c(src);
        assert!(tree.root_node().has_error());
    }
}
