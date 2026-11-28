use super::FunctionMetric;
use crate::syntax::Syntax;
use tree_sitter::Node;

#[derive(Debug)]
pub struct LineCounts {
    pub total: usize,
    pub blank: usize,
    pub comment: usize,
    pub code: usize,
    pub bytes: usize,
}

pub struct CodeLines;

impl CodeLines {
    pub const NAME: &str = "Lines";
}

impl FunctionMetric for CodeLines {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn measure(&self, syntax: &dyn Syntax, func: Node, _source: &str) -> usize {
        count_code_lines(syntax, func)
    }
}

fn mark_lines(syntax: &dyn Syntax, node: Node, has_code: &mut [bool], has_comment: &mut [bool]) {
    if node.start_byte() == node.end_byte() {
        return;
    }

    let start = node.start_position().row;
    let end = node.end_position().row;

    if syntax.is_comment(node) {
        has_comment[start..=end].fill(true);
        return;
    }

    if node.child_count() == 0 {
        has_code[start..=end].fill(true);
        return;
    }

    for i in 0..node.child_count() {
        mark_lines(syntax, node.child(i).unwrap(), has_code, has_comment);
    }
}

pub fn count_lines(syntax: &dyn Syntax, root: Node, source: &str) -> LineCounts {
    let total = source.lines().count();
    let mut has_code = vec![false; total];
    let mut has_comment = vec![false; total];

    mark_lines(syntax, root, &mut has_code, &mut has_comment);

    let mut count = LineCounts {
        total,
        blank: 0,
        comment: 0,
        code: 0,
        bytes: source.len(),
    };

    for (code, comment) in has_code.iter().zip(&has_comment) {
        if *code {
            count.code += 1;
        } else if *comment {
            count.comment += 1;
        } else {
            count.blank += 1;
        }
    }
    count
}

pub fn count_code_lines(syntax: &dyn Syntax, node: Node) -> usize {
    let rows = node.end_position().row + 1;
    let mut has_code = vec![false; rows];
    let mut has_comments = vec![false; rows];
    mark_lines(syntax, node, &mut has_code, &mut has_comments);
    has_code.iter().filter(|&&c| c).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::c::CSyntax;
    use crate::syntax::rust::RustSyntax;
    use crate::syntax::{Language, parse, parse_c};

    #[test]
    fn code_lines_through_the_trait() {
        let src = "int f(int a) {\n    // hi\n\n    return a;\n}\n";
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();
        assert_eq!(func.kind(), "function_definition");

        let metric = CodeLines;
        assert_eq!(metric.name(), "Lines");
        assert_eq!(metric.measure(&CSyntax, func, src), 3);
    }

    #[test]
    fn preprocessor_lines_count_as_code() {
        let src = "#include <stdio.h>\n\n// hi\nint x;\nreturn x;\n";
        let tree = parse_c(src);
        let counts = count_lines(&CSyntax, tree.root_node(), src);

        assert_eq!(counts.total, 5);
        assert_eq!(counts.blank, 1);
        assert_eq!(counts.comment, 1);
        assert_eq!(counts.code, 3);
        assert_eq!(counts.bytes, src.len());
    }

    #[test]
    fn counts_block_comments() {
        let src = "/* one line */\nint a;\n/* start\n   middle\n   end */\nint b;\n";
        let tree = parse_c(src);
        let counts = count_lines(&CSyntax, tree.root_node(), src);
        assert_eq!(counts.comment, 4);
        assert_eq!(counts.code, 2);
    }

    #[test]
    fn one_line_block_comment_does_not_swallow_next_line() {
        let src = "/* x */\nint a;\n";
        let tree = parse_c(src);
        let counts = count_lines(&CSyntax, tree.root_node(), src);
        assert_eq!(counts.code, 1);
        assert_eq!(counts.comment, 1);
    }

    #[test]
    fn tree_line_count_handles_comments_and_strings() {
        let src = "int a = 1; /* start\n   end */\nchar *s = \"/*\";\nint b = 2;\n";
        let tree = parse_c(src);
        let counts = count_lines(&CSyntax, tree.root_node(), src);
        assert_eq!(counts.code, 3);
        assert_eq!(counts.comment, 1);
    }

    #[test]
    fn tree_line_count_handles_empty_string() {
        let src = "";
        let tree = parse_c(src);
        let counts = count_lines(&CSyntax, tree.root_node(), src);
        assert_eq!(counts.code, 0);
        assert_eq!(counts.comment, 0);
    }

    #[test]
    fn tree_line_count_handles_blank_only_files() {
        for src in ["\n\n", "   \n"] {
            let tree = parse_c(src);
            let counts = count_lines(&CSyntax, tree.root_node(), src);
            assert_eq!(counts.code, 0);
            assert_eq!(counts.blank, counts.total);
        }
    }

    #[test]
    fn counts_code_lines_of_one_function() {
        let src = "int x;\n\nint add(int a, int b)\n{\n    // sum\n\n    return a + b;\n}\n";
        let tree = parse_c(src);
        let func = tree.root_node().child(1).unwrap();
        assert_eq!(func.kind(), "function_definition");
        assert_eq!(count_code_lines(&CSyntax, func), 4);
    }

    #[test]
    fn counts_rust_comment_kinds() {
        let src = "/// doc\nfn f() {\n    // line\n    /* block\n       more */\n    let s = \"// not a comment\";\n}\n";
        let tree = parse(Language::Rust, src);
        let counts = count_lines(&RustSyntax, tree.root_node(), src);
        assert_eq!(counts.comment, 4); // ///, //, and the two-line /* */
        assert_eq!(counts.code, 3); // fn, let, }
    }
}
