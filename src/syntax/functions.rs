use tree_sitter::Node;

#[derive(Debug)]
pub struct FunctionInfo<'tree> {
    pub name: String,
    pub node: Node<'tree>,
    pub start_line: usize,
    pub end_line: usize,
}

fn function_name(func: Node, source: &str) -> String {
    let mut node = func;
    while let Some(declarator) = node.child_by_field_name("declarator") {
        node = declarator;
    }
    node.utf8_text(source.as_bytes()).unwrap_or("?").to_string()
}

pub(crate) fn function_declarator(func: Node) -> Option<Node> {
    let mut node = func;
    while let Some(declarator) = node.child_by_field_name("declarator") {
        if declarator.kind() == "function_declarator" {
            return Some(declarator);
        }
        node = declarator;
    }
    None
}

pub fn find_functions<'tree>(node: Node<'tree>, source: &str, out: &mut Vec<FunctionInfo<'tree>>) {
    if node.kind() == "function_definition" {
        out.push(FunctionInfo {
            name: function_name(node, source),
            node,
            start_line: node.start_position().row + 1,
            end_line: node.end_position().row + 1,
        });
    }

    for i in 0..node.child_count() {
        find_functions(node.child(i).unwrap(), source, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse_c;

    #[test]
    fn finds_funcion_declarator_through_pointers() {
        let src = "char **split(char *s) { return 0; }";
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();
        let declarator = function_declarator(func).unwrap();
        assert_eq!(declarator.kind(), "function_declarator");
    }

    #[test]
    fn function_name_through_pointer_declarator() {
        let src = r#"
static char *dup(const char *s) {
    return 0;
}
"#;
        let tree = parse_c(src);
        let root = tree.root_node();

        let mut functions = Vec::new();
        find_functions(root, src, &mut functions);

        let dup_count = functions.iter().filter(|x| x.name == "dup").count();

        assert_eq!(dup_count, 1);
    }

    #[test]
    fn finds_functions_inside_ifdef() {
        let src = r#"
#include <stdio.h>
int add(int a, int b) {
    return a + b;
}

static char *dup(const char *s) {
    return 0;
}

#ifdef DEBUG
void debug_log(const char *msg) {
    printf("%s\n", msg);
}
#endif
"#;
        let tree = parse_c(src);
        let mut functions = Vec::new();
        find_functions(tree.root_node(), src, &mut functions);

        assert_eq!(functions.len(), 3);
        assert_eq!(functions[1].name, "dup"); // through the pointer declarator
        assert_eq!(functions[2].name, "debug_log"); // inside #ifdef
        assert_eq!(functions[2].start_line, 12);
    }
}
