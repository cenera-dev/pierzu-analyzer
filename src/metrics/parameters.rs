use crate::metrics::functions::function_declarator;
use tree_sitter::Node;

fn is_void_parameter(param: Node, source: &str) -> bool {
    if param.child_by_field_name("declarator").is_some() {
        return false;
    }
    match param.child_by_field_name("type") {
        Some(ty) => ty.utf8_text(source.as_bytes()) == Ok("void"),
        None => false,
    }
}

pub fn count_parameters(func: Node, source: &str) -> usize {
    let Some(declarator) = function_declarator(func) else {
        return 0;
    };
    let Some(params) = declarator.child_by_field_name("parameters") else {
        return 0;
    };

    let mut cursor = params.walk();
    params
        .named_children(&mut cursor)
        .filter(|p| p.kind() == "parameter_declaration" || p.kind() == "variadic_parameter")
        .filter(|p| !is_void_parameter(*p, source))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::functions::find_functions;
    use crate::parse::parse_c;

    #[test]
    fn count_paramenters_success() {
        let src = r#"
int none(void) { return 0; }
int two(int a, char *b) { return a; }
int log_it(const char *fmt, ...) { return 0; }
int empty() { return 0; }
int commented(int a /* why */) { return a; }
"#;

        let tree = parse_c(src);
        let mut functions = Vec::new();
        find_functions(tree.root_node(), src, &mut functions);
        let counts: Vec<usize> = functions
            .iter()
            .map(|f| count_parameters(f.node, src))
            .collect();
        assert_eq!(counts, vec![0, 2, 2, 0, 1]);
    }
}
