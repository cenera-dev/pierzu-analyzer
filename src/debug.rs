use tree_sitter::Node;

pub fn print_tree(node: Node, field: Option<&str>, source: &str, depth: usize) {
    let indent = "  ".repeat(depth);
    let line = node.start_position().row + 1;
    let label = match field {
        Some(name) => format!("{name}: "),
        None => String::new(),
    };

    if !node.is_named() {
        println!("{line:>3} {indent}{label}{:?}", node.kind());
    } else if node.child_count() == 0 {
        let text = node.utf8_text(source.as_bytes()).unwrap_or("?");
        println!("{line:>3} {indent} {label}{} {text:?}", node.kind());
    } else {
        println!("{line:>3} {indent} {label}{}", node.kind());
    }

    for i in 0..node.child_count() {
        let child = node.child(i).unwrap();
        let child_field = node.field_name_for_child(i);
        print_tree(child, child_field, source, depth + 1);
    }
}
