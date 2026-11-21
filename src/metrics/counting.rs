use tree_sitter::Node;

pub fn count_kind(node: Node, kind: &str) -> usize {
    let mut count = 0;

    if node.kind() == kind {
        count += 1;
    }

    for i in 0..node.child_count() {
        let child = node.child(i).unwrap();
        count += count_kind(child, kind);
    }
    count
}

pub fn count_bool_ops(node: Node) -> usize {
    count_kind(node, "&&") + count_kind(node, "||")
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::parse::parse_c;

    #[test]
    fn count_only_real_boolean_operators() {
        let src = r#"
        int f(int a, int b, int c) {
            if (a && b || c) {
                printf(\"&& || in a string\");
            }
            // a && b in a comment
            return 0;
        }"#;
        let tree = parse_c(src);
        assert_eq!(count_bool_ops(tree.root_node()), 2);
    }

    #[test]
    fn count_kind_if_statements() {
        let src = r#"
int g(int x) {
    if (x > 0) {
        if (x > 10) {
            return 2;
        }
        return 1;
    } else if (x < 0) {
        return -1;
    }
    return 0;
}
"#;
        let tree = parse_c(src);
        assert_eq!(count_kind(tree.root_node(), "if_statement"), 3);
    }
}
