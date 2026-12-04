//! Valid code that the Rust grammar cannot read, but reads right when a word of it is blank space.

use super::Rust;
use crate::Language;
use crate::walk::{descendants, descendants_outside};
use pierzu_core::ParsedFile;
use std::ops::Range;
use tree_sitter::Node;

/// The `safe` and `unsafe` qualifiers of declarations in an `unsafe extern` block that the grammar reads as errors
/// (`pub safe fn f();`, `unsafe static X: u8;`). A declaration there has no body, so its qualifier hides no code.
pub(super) fn unreadable_forms(file: &ParsedFile) -> Vec<Vec<Range<usize>>> {
    let source = file.source();
    descendants(file.tree().root_node())
        .filter(|node| node.kind() == "foreign_mod_item" && node.has_error())
        .filter(|block| {
            code_leaves(*block)
                .next()
                .map(|word| &source[word.byte_range()])
                == Some("unsafe")
        })
        .filter_map(|block| block.child_by_field_name("body"))
        .flat_map(|body| unread_qualifiers(body, source))
        .map(|qualifier| vec![qualifier])
        .collect()
}

fn unread_qualifiers(body: Node, source: &str) -> Vec<Range<usize>> {
    let words: Vec<Node> = code_leaves(body).collect();
    let text = |node: &Node| &source[node.byte_range()];
    words
        .windows(3)
        .filter(|three| {
            let (before, qualifier, after) = (three[0], three[1], three[2]);
            matches!(
                (text(&qualifier), text(&after)),
                ("safe", "fn" | "static") | ("unsafe", "static")
            ) && qualifier.parent().is_some_and(|parent| parent.is_error())
                && starts_a_declaration_after(before, body)
        })
        .map(|three| three[1].byte_range())
        .collect()
}

/// Whether a declaration can start right after `word`: after the block's `{`, the end of a readable item of the block
/// (a declaration, an attribute, a macro call) or a visibility (`pub`, `pub(crate)`).
fn starts_a_declaration_after(word: Node, body: Node) -> bool {
    if word.kind() == "{" {
        return word.parent() == Some(body);
    }
    std::iter::successors(word.parent(), Node::parent)
        .take_while(|ancestor| *ancestor != body)
        .filter(|ancestor| ancestor.end_byte() == word.end_byte())
        .any(|ancestor| {
            ancestor.kind() == "visibility_modifier"
                || (ancestor.parent() == Some(body) && !ancestor.is_error())
        })
}

fn code_leaves(node: Node) -> impl Iterator<Item = Node> {
    descendants_outside(node, |node| Rust.is_comment(node))
        .filter(|node| node.child_count() == 0 && !node.is_missing() && !Rust.is_comment(*node))
}

#[cfg(test)]
mod tests {
    use crate::{Rust, parse_source};
    use pierzu_core::ParsedFile;

    fn parse(source: &str) -> ParsedFile {
        parse_source(&Rust, "a.rs".into(), source.to_owned()).unwrap()
    }

    /// `blanked` marks with `~` what is read as blank space.
    #[track_caller]
    fn assert_read(source: &str, blanked: &str) {
        let file = parse(source);
        assert!(!file.has_parse_errors(), "{source}");
        assert_eq!(source.len(), blanked.len(), "{source}");
        assert_eq!(file.source(), blanked.replace('~', " "), "{source}");
    }

    #[test]
    fn qualifiers_of_declarations_in_an_unsafe_extern_block_are_read() {
        for (source, blanked) in [
            (
                "unsafe extern \"C\" {\n    pub safe fn a() -> u32;\n}\n",
                "unsafe extern \"C\" {\n    pub ~~~~ fn a() -> u32;\n}\n",
            ),
            (
                "unsafe extern \"C\" {\n    safe fn a();\n    pub(crate) safe static B: u8;\n}\n",
                "unsafe extern \"C\" {\n    ~~~~ fn a();\n    pub(crate) ~~~~ static B: u8;\n}\n",
            ),
            (
                "unsafe extern \"C\" {\n    pub unsafe static C: u32;\n    unsafe static mut D: u8;\n}\n",
                "unsafe extern \"C\" {\n    pub ~~~~~~ static C: u32;\n    ~~~~~~ static mut D: u8;\n}\n",
            ),
            (
                "unsafe extern {\n    #[link_name = \"x\"]\n    pub safe fn a();\n    /* c */ safe /* d */ fn b();\n}\n",
                "unsafe extern {\n    #[link_name = \"x\"]\n    pub ~~~~ fn a();\n    /* c */ ~~~~ /* d */ fn b();\n}\n",
            ),
            (
                "macro_rules! declare { ($n:ident) => { fn $n(); }; }\nunsafe extern \"C\" {\n    #![allow(dead_code)]\n    safe fn a();\n    declare! { b }\n    safe fn c();\n    declare!(d);\n    safe fn e();\n}\n",
                "macro_rules! declare { ($n:ident) => { fn $n(); }; }\nunsafe extern \"C\" {\n    #![allow(dead_code)]\n    ~~~~ fn a();\n    declare! { b }\n    ~~~~ fn c();\n    declare!(d);\n    ~~~~ fn e();\n}\n",
            ),
            (
                "mod m {\n    unsafe extern \"C\" {\n        pub(in crate::m) safe fn a();\n    }\n}\n",
                "mod m {\n    unsafe extern \"C\" {\n        pub(in crate::m) ~~~~ fn a();\n    }\n}\n",
            ),
        ] {
            assert_read(source, blanked);
        }
    }

    #[test]
    fn qualifiers_the_grammar_reads_stay() {
        let source = "unsafe extern \"C\" {\n    pub safe fn a();\n    pub unsafe fn b();\n    pub fn c();\n}\n";
        let blanked = "unsafe extern \"C\" {\n    pub ~~~~ fn a();\n    pub unsafe fn b();\n    pub fn c();\n}\n";
        assert_read(source, blanked);
    }

    #[test]
    fn an_extern_block_without_qualifiers_is_unchanged() {
        let source = "unsafe extern \"C\" {\n    pub fn a() -> u32;\n    pub static B: u32;\n}\n";
        assert_read(source, source);
    }

    #[test]
    fn other_errors_stay() {
        for source in [
            "extern \"C\" {\n    pub safe fn a();\n}\n",
            "pub safe fn a() {}\n",
            "unsafe extern \"C\" {\n    pub safer fn a();\n}\n",
            "unsafe extern \"C\" {\n    pub safe safe fn a();\n}\n",
            "unsafe extern \"C\" {\n    safe const A: u8;\n}\n",
            "unsafe extern \"C\" {\n    pub safe fn a() -> ;\n}\n",
            "unsafe extern \"C\" {\n    garbage safe fn a();\n}\n",
        ] {
            assert!(parse(source).has_parse_errors(), "{source}");
        }
    }

    #[test]
    fn a_qualifier_the_grammar_reads_is_not_blank_next_to_an_error() {
        let source =
            "unsafe extern \"C\" {\n    pub safe fn a() -> u32\n    pub unsafe fn b();\n}\n";
        let file = parse(source);
        assert!(file.has_parse_errors());
        assert!(file.source().contains("pub unsafe fn b();"));
    }

    #[test]
    fn an_error_after_the_block_stays_and_the_block_is_read() {
        let source = "unsafe extern \"C\" {\n    pub safe fn a();\n}\nfn g( {\n";
        let file = parse(source);
        assert!(file.has_parse_errors());
        assert!(
            file.source()
                .starts_with("unsafe extern \"C\" {\n    pub      fn a();")
        );
    }
}
