use tree_sitter::Node;

pub fn cyclomatic_complexity(func: Node) -> usize {
    1 + count_decision(func)
}

pub fn max_nesting_depth(node: Node) -> usize {
    max_depth(node, 0)
}

pub fn cognitive_complexity(func: Node) -> usize {
    cognitive(func, 0)
}

fn is_decision(node: Node) -> bool {
    match node.kind() {
        "if_statement"
        | "for_statement"
        | "while_statement"
        | "do_statement"
        | "conditional_expression"
        | "&&"
        | "||" => true,
        "case_statement" => node.child_by_field_name("value").is_some(),
        _ => false,
    }
}

fn count_decision(node: Node) -> usize {
    let mut count = if is_decision(node) { 1 } else { 0 };
    let mut cursor = node.walk();

    for child in node.children(&mut cursor) {
        count += count_decision(child);
    }
    count
}

fn is_nesting(node: Node) -> bool {
    matches!(
        node.kind(),
        "if_statement" | "for_statement" | "while_statement" | "do_statement" | "switch_statement"
    )
}

fn is_else_if(node: Node) -> bool {
    node.kind() == "if_statement" && node.parent().is_some_and(|p| p.kind() == "else_clause")
}

fn max_depth(node: Node, depth: usize) -> usize {
    let depth = if is_nesting(node) && !is_else_if(node) {
        depth + 1
    } else {
        depth
    };

    let mut max = depth;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        max = max.max(max_depth(child, depth));
    }
    max
}

fn has_operator(node: Node, op: &str) -> bool {
    node.kind() == "binary_expression"
        && node
            .child_by_field_name("operator")
            .is_some_and(|p| p.kind() == op)
}

fn starts_bool_sequence(node: Node) -> bool {
    for op in ["&&", "||"] {
        if has_operator(node, op) {
            return !node.parent().is_some_and(|p| has_operator(p, op));
        }
    }
    false
}

fn cognitive(node: Node, nesting: usize) -> usize {
    let mut score = 0;
    let mut child_nesting = nesting;

    match node.kind() {
        "if_statement" if is_else_if(node) => score += 1,
        "if_statement"
        | "for_statement"
        | "while_statement"
        | "do_statement"
        | "switch_statement"
        | "conditional_expression" => {
            score += 1 + child_nesting;
            child_nesting = nesting + 1;
        }
        "else_clause" if is_plain_else(node) => score += 1,
        "goto_statement" => score += 1,
        _ if starts_bool_sequence(node) => score += 1,
        _ => {}
    }

    let mut cursor = node.walk();

    for child in node.children(&mut cursor) {
        score += cognitive(child, child_nesting);
    }
    score
}

fn is_plain_else(node: Node) -> bool {
    node.kind() == "else_clause"
        && node
            .named_child(0)
            .is_some_and(|p| p.kind() != "if_statement")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_c;

    fn complexity_of(src: &str) -> usize {
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();
        assert_eq!(func.kind(), "function_definition");
        cyclomatic_complexity(func)
    }

    fn depth_of(src: &str) -> usize {
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();
        assert_eq!(func.kind(), "function_definition");
        max_nesting_depth(func)
    }

    fn cognitive_of(src: &str) -> usize {
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();

        assert_eq!(func.kind(), "function_definition");
        cognitive_complexity(func)
    }

    #[test]
    fn straight_line_function_is_one() {
        assert_eq!(complexity_of("int f(void) { return 1; }"), 1);
    }

    #[test]
    fn counts_branches_loops_and_boolean_operators() {
        let src = r#"
int f(int a, int b) {
    if (a && b) {
        return 1;
    } else if (a || b) {
        return 2;
    }
    for (int i = 0; i < a; i++) {}
    while (a) { a--; }
    do { b--; } while (b);
    return a > b ? a : b;
}
"#;
        // 1 + if + && + else-if + || + for + while + do + ?: = 9
        assert_eq!(complexity_of(src), 9);
    }

    #[test]
    fn counts_cases_but_not_default() {
        let src = r#"
int f(int x) {
    switch (x) {
        case 1: return 10;
        case 2: return 20;
        default: return 0;
    }
}
"#;
        assert_eq!(complexity_of(src), 3);
    }

    #[test]
    fn flat_function_has_zero_depth() {
        assert_eq!(depth_of("int f(void) { return 1; }"), 0);
    }

    #[test]
    fn nested_blocks_add_depth() {
        let src = r#"
void f(int a) {
    for (int i = 0; i < a; i++) {
        if (i) {
            while (a) { a--; }
        }
    }
    if (a) {}
}
"#;
        assert_eq!(depth_of(src), 3);
    }

    #[test]
    fn else_if_chain_is_not_deeper() {
        let src = r#"
void f(int a) {
    if (a == 1) {
    } else if (a == 2) {
    } else if (a == 3) {
        if (a) {}
    } else {
    }
}
"#;
        assert_eq!(depth_of(src), 2);
    }

    #[test]
    fn cognitive_nesting_costs_more() {
        let src = r#"
void f(int a) {
    for (int i = 0; i < a; i++) {
        if (i) {
            while (a) { a--; }
        }
    }
}
"#;
        // for: 1 + 0, if: 1 + 1, while: 1 + 2
        assert_eq!(cognitive_of(src), 6);
    }

    #[test]
    fn cognitive_switch_counts_once() {
        let src = r#"
int f(int x) {
    switch (x) {
        case 1: return 10;
        case 2: return 20;
        default: return 0;
    }
}
"#;
        assert_eq!(cognitive_of(src), 1);
    }

    #[test]
    fn cognitive_else_if_chain_is_flat() {
        let src = r#"
void f(int a) {
    if (a == 1) {
    } else if (a == 2) {
    } else if (a == 3) {
        if (a) {}
    }
}
"#;
        // if: 1, else if: 1, else if: 1, nested if: 1 + 1
        assert_eq!(cognitive_of(src), 5);
    }

    #[test]
    fn cognitive_plain_else_and_goto() {
        let src = r#"
void f(int a) {
    if (a) {
        goto done;
    } else {
        a = 1;
    }
done:
    return;
}
"#;
        // if: 1, goto: 1, else: 1
        assert_eq!(cognitive_of(src), 3);
    }

    #[test]
    fn cognitive_boolean_sequences() {
        assert_eq!(
            cognitive_of("int f(int a, int b, int c) { return a && b && c; }"),
            1
        );
        assert_eq!(
            cognitive_of("int f(int a, int b, int c) { return a && b || c; }"),
            2
        );
        assert_eq!(
            cognitive_of("int f(int a, int b, int c) { return a || b && c; }"),
            2
        );
    }
}
