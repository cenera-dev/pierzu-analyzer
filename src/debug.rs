use tree_sitter::Node;

pub fn print_tree(node: Node, field: Option<&str>, source: &str, depth: usize) {
    println!("{}", node_line(node, field, source, depth));

    for i in 0..node.child_count() {
        let child = node.child(i).unwrap();
        let child_field = node.field_name_for_child(i);
        print_tree(child, child_field, source, depth + 1);
    }
}

/// One line of the tree: row, indent, field name, kind, and the text of leaf nodes.
fn node_line(node: Node, field: Option<&str>, source: &str, depth: usize) -> String {
    let indent = "  ".repeat(depth);
    let line = node.start_position().row + 1;
    let label = match field {
        Some(name) => format!("{name}: "),
        None => String::new(),
    };

    if !node.is_named() {
        format!("{line:>3} {indent}{label}{:?}", node.kind())
    } else if node.child_count() == 0 {
        let text = node.utf8_text(source.as_bytes()).unwrap_or("?");
        format!("{line:>3} {indent} {label}{} {text:?}", node.kind())
    } else {
        format!("{line:>3} {indent} {label}{}", node.kind())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse_c;

    #[test]
    fn node_line_shows_field_kind_and_leaf_text() {
        let src = "int x;";
        let tree = parse_c(src);
        let declaration = tree.root_node().child(0).unwrap();
        let name = declaration.child_by_field_name("declarator").unwrap();

        assert_eq!(node_line(declaration, None, src, 1), "  1    declaration");
        assert_eq!(
            node_line(name, Some("declarator"), src, 2),
            "  1      declarator: identifier \"x\""
        );
        let semicolon = declaration.child(2).unwrap();
        assert_eq!(node_line(semicolon, None, src, 2), "  1     \";\"");
    }
}
