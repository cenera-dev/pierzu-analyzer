//! Valid preprocessor lines where the grammar takes the code below as part of the line.

use super::lexer::Lexer;
use crate::walk::descendants;
use pierzu_core::ParsedFile;
use std::ops::RangeInclusive;
use tree_sitter::Node;

pub(super) fn swallowed_lines(file: &ParsedFile) -> Vec<RangeInclusive<usize>> {
    descendants(file.tree().root_node())
        .filter(|node| {
            matches!(
                node.kind(),
                "preproc_def" | "preproc_function_def" | "preproc_call"
            )
        })
        .filter_map(|node| {
            let directive = &file.source()[node.byte_range()];
            let taken_end = taken_end(node, directive)?;
            let first = node.start_position().row + 1;
            Some(first..=first + directive[..taken_end].matches('\n').count())
        })
        .collect()
}

/// Where the text that does not belong to the line ends in `directive`, the text of `node`.
fn taken_end(node: Node, directive: &str) -> Option<usize> {
    if !directive.trim_end().contains('\n') {
        return None;
    }
    let mut line = Lexer::with_long_raw_strings(directive);
    line.next();
    let line_end = line.position();
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter_map(|child| {
            let range =
                child.start_byte() - node.start_byte()..child.end_byte() - node.start_byte();
            let can_take_code = match child.kind() {
                "preproc_arg" => true,
                "comment" => range.start < line_end,
                _ => false,
            };
            let taken = directive
                .get(line_end..range.end)
                .filter(|_| can_take_code)?;
            let taken = taken.trim_end_matches(|c: char| c.is_whitespace() || c == '\\');
            (!taken.is_empty()).then_some(line_end + taken.len())
        })
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, Language, parse_source};

    const FUNCTION: &str = "int f(int a) { return 0; }\n";

    fn parse(source: &str) -> ParsedFile {
        parse_source(&Cpp, "a.cpp".into(), source.to_owned()).unwrap()
    }

    fn swallowed(source: &str) -> Vec<(usize, usize)> {
        swallowed_lines(&parse(source))
            .into_iter()
            .map(RangeInclusive::into_inner)
            .collect()
    }

    #[test]
    fn a_line_that_takes_the_function_below_is_found() {
        for line in [
            "#define E \n",
            "#define E\t\r\n",
            "#define E(x) \n",
            "#define E \n\n",
            "  #  define E \n",
            "#define E \\\n\n",
            "#define E\\\r\n\r\n",
            "#define E /* c */ \n",
            "#define E /* c\n d */ \n",
            "#define E 1 ///\n",
            "#define E a /\n",
            "#define E 1 // http://a/b/\n",
            "#define E \"a\" // b/\n",
            "#undef E ///\n",
            "#pragma message(\"a\") ///\n",
            "#pragma message(R\"(a ///\n",
            "#pragma \n",
            "#pragma /* c */ \n",
        ] {
            let source = format!("{line}{FUNCTION}");
            assert_eq!(swallowed(&source).len(), 1, "{source:?}");
            let file = parse(&source);
            assert!(!file.has_parse_errors(), "{source:?}");
            assert!(Cpp.function_units(&file).is_empty(), "{source:?}");
        }
    }

    #[test]
    fn the_lines_go_from_the_directive_to_the_last_line_it_takes() {
        assert_eq!(
            swallowed(&format!("int a;\n#define E \n\n{FUNCTION}")),
            [(2, 4)]
        );
        assert_eq!(
            swallowed(&format!(
                "#define E \n{FUNCTION}#define G 1 ///\n{FUNCTION}"
            )),
            [(1, 2), (3, 4)]
        );
        assert_eq!(
            swallowed("struct S {\n#define E \n  int f() { return 0; }\n};\n"),
            [(2, 3)]
        );
    }

    #[test]
    fn a_line_that_takes_only_itself_is_not_found() {
        for line in [
            "#define E\n",
            "#define E 1 \n",
            "#define E // c\n",
            "#define E ///\n",
            "#define E \n// c\n",
            "#define E 1 \\\n  + 2 \\\n  + 3\n",
            "#define E(x) \\\r\n  do { x; } while (0)\r\n",
            "#define E \\\n  1\n",
            "#define E 1 // c \\\n d\n",
            "#define E R\"(a\nb/\nc)\"\n",
            "#define E 1 // a //\n",
            "#define E 1 /* c\n d */\n",
            "#define E\n/* c\n d */\n",
            "#pragma message(R\"(a/\nb)\")\n",
            "#undef E // c\n/* c */\n",
            "#define E 1 ///\n\\\n\n",
            "#define E 'a'\n",
            "#define E \"//\"\n",
            "#define E a / b\n",
            "#pragma once \n",
            "#pragma warning(disable: 4100) // c\n",
            "#undef E\n",
            "#define E 1 \\\n\n",
        ] {
            let source = format!("{line}{FUNCTION}");
            assert_eq!(swallowed(&source), [], "{source:?}");
            assert_eq!(Cpp.function_units(&parse(&source)).len(), 1, "{source:?}");
        }
    }

    #[test]
    fn a_line_that_opens_a_comment_the_code_below_is_in_is_found() {
        for line in [
            "#define E \"src/*.h\"\n",
            "#define E 1 // src/*.h\n",
            "#define E 1 ///* c\n",
            "#define E(x) \"src/*.h\"\n",
            "#pragma message(\"a/*.h\")\n",
            "#pragma include_alias(<a/*.h>, <b.h>)\n",
            "#pragma GCC dependency <a/*b>\n",
            "#import <a/*b>\n",
        ] {
            let source = format!("{line}{FUNCTION}/* c */\nint g() {{ return 0; }}\n");
            assert_eq!(swallowed(&source), [(1, 3)], "{source:?}");
            let file = parse(&source);
            assert!(!file.has_parse_errors(), "{source:?}");
            assert_eq!(Cpp.function_units(&file).len(), 1, "{source:?}");
        }
    }

    #[test]
    fn a_comment_line_below_is_taken_too() {
        assert_eq!(
            swallowed("#define E 1 ///\n// NOLINTNEXTLINE\nint a;\n"),
            [(1, 2)]
        );
    }

    #[test]
    fn blank_lines_after_the_taken_code_are_not_taken() {
        assert_eq!(swallowed("#define E \nint x; \\\n\nint y;\n"), [(1, 2)]);
    }

    #[test]
    fn a_line_at_the_end_of_the_file_takes_nothing() {
        for line in [
            "#define E \n",
            "#define E \n\n",
            "#pragma \n",
            "#define E 1 ///\n",
        ] {
            assert_eq!(swallowed(&format!("{FUNCTION}{line}")), [], "{line:?}");
        }
    }
}
