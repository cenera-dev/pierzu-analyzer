//! Function units of a Rust file and their qualified names.

use crate::paths::normalize;
use pierzu_core::{ParsedFile, Unit};
use std::path::{Component, Path, PathBuf};
use tree_sitter::Node;

/// Every `function_item` (free functions, methods, trait default methods, nested functions), in source order.
/// Trait method signatures have no body and are not units; closures are part of their function. Macro bodies are
/// opaque token trees, so functions written inside a macro are not seen.
pub(super) fn function_units(file: &ParsedFile) -> Vec<Unit> {
    let mut walk = Walk {
        source: file.source(),
        scope: module_path(file.name_path()),
        units: Vec::new(),
    };
    walk.run(file.tree().root_node());
    walk.units
}

struct Walk<'a> {
    source: &'a str,
    /// Names enclosing the current node: module path, then modules, impls, traits and functions.
    scope: Vec<String>,
    units: Vec<Unit>,
}

/// Work left to do. The walk keeps its own stack instead of recursing, so a deeply nested file (a long
/// `else if` chain, a huge expression) can't overflow the thread's stack.
enum Step<'tree> {
    Visit(Node<'tree>),
    PopScope,
}

impl Walk<'_> {
    fn run(&mut self, root: Node) {
        let mut stack = Vec::new();
        push_children(&mut stack, root);
        while let Some(step) = stack.pop() {
            match step {
                Step::PopScope => {
                    self.scope.pop();
                }
                Step::Visit(node) => self.visit(node, &mut stack),
            }
        }
    }

    fn visit<'tree>(&mut self, node: Node<'tree>, stack: &mut Vec<Step<'tree>>) {
        let (scope, body) = match node.kind() {
            "function_item" => (self.function(node), Some(node)),
            "mod_item" | "trait_item" => (
                node.child_by_field_name("name")
                    .map(|name| self.identifier(name)),
                node.child_by_field_name("body"),
            ),
            "impl_item" => (self.impl_name(node), node.child_by_field_name("body")),
            _ => (None, Some(node)),
        };
        // A `mod x;` declaration has no body and adds nothing. A body whose owner has no readable name (code the
        // parser had to recover from) is still walked, just without an extra scope, so its functions stay units.
        let Some(body) = body else {
            return;
        };
        if let Some(scope) = scope {
            self.scope.push(scope);
            stack.push(Step::PopScope);
        }
        push_children(stack, body);
    }

    fn function(&mut self, node: Node) -> Option<String> {
        let name_node = node.child_by_field_name("name")?;
        let name = self.identifier(name_node);
        self.units
            .push(Unit::function(self.qualified(&name), node, name_node));
        Some(name)
    }

    fn qualified(&self, name: &str) -> String {
        format!("{}::{name}", self.scope.join("::"))
    }

    /// `Parser` for an inherent impl, `<Parser as Display>` for a trait impl; generic arguments are dropped.
    fn impl_name(&self, node: Node) -> Option<String> {
        let ty = self.type_name(node.child_by_field_name("type")?);
        Some(match node.child_by_field_name("trait") {
            Some(tr) => format!("<{ty} as {}>", self.type_name(tr)),
            None => ty,
        })
    }

    /// A type as written (paths like `super::X` are not resolved), without generic arguments or lifetimes:
    /// `Foo<T>` → `Foo`, `a::B<'a>` → `a::B`, `&mut Foo<T>` → `&mut Foo`, `dyn Shape` → `<dyn Shape>` (the
    /// form Rust paths use for it).
    fn type_name(&self, node: Node) -> String {
        let field = |name| node.child_by_field_name(name);
        match node.kind() {
            "generic_type" => {
                field("type").map_or_else(|| self.text(node), |ty| self.type_name(ty))
            }
            "scoped_type_identifier" | "scoped_identifier" => {
                match (field("path"), field("name")) {
                    (Some(path), Some(name)) => {
                        format!("{}::{}", self.type_name(path), self.identifier(name))
                    }
                    (None, Some(name)) => self.identifier(name),
                    _ => self.text(node),
                }
            }
            "reference_type" => {
                let mutable = if has_child(node, "mutable_specifier") {
                    "mut "
                } else {
                    ""
                };
                let inner = field("type").map_or_else(String::new, |ty| self.type_name(ty));
                format!("&{mutable}{inner}")
            }
            "dynamic_type" => match field("trait") {
                Some(tr) => format!("<dyn {}>", self.type_name(tr)),
                None => self.text(node),
            },
            "type_identifier" | "identifier" => self.identifier(node),
            _ => self.text(node),
        }
    }

    /// A name without its raw-identifier prefix (`r#match` → `match`), so `#` only ever starts a `#N` suffix.
    fn identifier(&self, node: Node) -> String {
        let text = &self.source[node.byte_range()];
        text.strip_prefix("r#").unwrap_or(text).to_string()
    }

    /// Source text with runs of whitespace collapsed to one space, so a name never spans lines.
    fn text(&self, node: Node) -> String {
        let text = &self.source[node.byte_range()];
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

fn push_children<'tree>(stack: &mut Vec<Step<'tree>>, node: Node<'tree>) {
    let start = stack.len();
    let mut cursor = node.walk();
    stack.extend(node.named_children(&mut cursor).map(Step::Visit));
    stack[start..].reverse();
}

fn has_child(node: Node, kind: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|child| child.kind() == kind)
}

/// `path` relative to the nearest crate directory above it (one whose `Cargo.toml` has a `package` table; a
/// workspace-only manifest is not a crate), searching no higher than `project_root`. Just the file name when no
/// crate contains it, so the result never holds `..` or an absolute prefix.
pub(super) fn crate_relative_path(path: &Path, project_root: &Path) -> PathBuf {
    let file_name = || path.file_name().map(PathBuf::from).unwrap_or_default();
    let (Some(path), Some(project_root)) = (normalize(path), normalize(project_root)) else {
        return file_name();
    };
    path.ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(&project_root))
        .find(|dir| is_crate_dir(dir))
        .and_then(|dir| path.strip_prefix(dir).ok())
        .filter(|relative| {
            relative
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
        })
        .map_or_else(file_name, Path::to_path_buf)
}

fn is_crate_dir(dir: &Path) -> bool {
    let Ok(manifest) = std::fs::read_to_string(dir.join("Cargo.toml")) else {
        return false;
    };
    manifest
        .trim_start_matches('\u{feff}')
        .parse::<toml::Table>()
        .is_ok_and(|manifest| manifest.contains_key("package"))
}

/// The module a file defines, from its crate-relative path: `src/lib.rs` and `src/main.rs` → `crate`,
/// `src/mod.rs` → `crate`, `src/a/mod.rs` → `a`, `src/a/b.rs` → `a::b` (`src/p/src/l.rs` → `p::src::l`). Binaries (`src/bin/x.rs`,
/// `src/bin/x/main.rs`) are crate roots like `src/main.rs`. Other crate files are named by their path
/// (`tests/cli.rs` → `tests::cli`, `build.rs` → `build`); a file in no crate (a bare file name) by its stem.
/// Only normal components count, so `./` or an absolute prefix never leaks into names.
pub(super) fn module_path(path: &Path) -> Vec<String> {
    let parts: Vec<String> = path
        .with_extension("")
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let mut module = match parts.split_first() {
        Some((first, rest)) if first == "src" && !rest.is_empty() => rest.to_vec(),
        // A bare file name is a file in no crate: its stem, whatever it is (`main.rs` → `main`).
        _ if parts.len() == 1 => return parts,
        _ => parts,
    };
    let parts: Vec<&str> = module.iter().map(String::as_str).collect();
    // Checked before `mod` is dropped: `src/bin/x/mod.rs` is a module of a binary, not its root.
    if matches!(
        parts[..],
        [] | ["lib"] | ["main"] | ["mod"] | ["bin", _] | ["bin", _, "main"]
    ) {
        return vec!["crate".to_string()];
    }
    if module.last().is_some_and(|last| last == "mod") {
        module.pop();
    }
    module
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rust, parse_source};

    fn module(path: &str) -> String {
        module_path(Path::new(path)).join("::")
    }

    fn names(source: &str) -> Vec<String> {
        let file = parse_source(&Rust, PathBuf::from("src/lib.rs"), source.to_string())
            .unwrap()
            .with_name_path(PathBuf::from("src/lib.rs"));
        function_units(&file)
            .into_iter()
            .map(|unit| unit.name)
            .collect()
    }

    #[test]
    fn deeply_nested_code_does_not_overflow_the_stack() {
        let depth = 20_000;
        let source = format!(
            "fn outer() {{ {} fn inner() {{}} {} }}",
            "{ ".repeat(depth),
            "} ".repeat(depth)
        );
        assert_eq!(names(&source), ["crate::outer", "crate::outer::inner"]);
    }

    #[test]
    fn functions_under_broken_headers_are_still_units() {
        let source = "trait { fn e() {} }\nimpl Foo for { fn c() {} }\n";
        assert_eq!(names(source), ["crate::e", "crate::Foo::c"]);
    }

    #[test]
    fn module_path_follows_the_file_path() {
        assert_eq!(module("src/lib.rs"), "crate");
        assert_eq!(module("src/main.rs"), "crate");
        assert_eq!(module("src/mod.rs"), "crate");
        assert_eq!(module("src/a/mod.rs"), "a");
        assert_eq!(module("src/a/b.rs"), "a::b");
        assert_eq!(module("src/bin/tool.rs"), "crate");
        assert_eq!(module("src/bin/tool/main.rs"), "crate");
        assert_eq!(module("src/bin/tool/args.rs"), "bin::tool::args");
        assert_eq!(module("src/bin/tool/mod.rs"), "bin::tool");
    }

    #[test]
    fn only_a_leading_src_directory_counts() {
        assert_eq!(module("src/parser/src/lexer.rs"), "parser::src::lexer");
        assert_eq!(module("src/foo/src.rs"), "foo::src");
        assert_eq!(module("examples/src/a.rs"), "examples::src::a");
    }

    #[test]
    fn a_file_in_no_crate_is_named_by_its_stem() {
        assert_eq!(module("util.rs"), "util");
        assert_eq!(module("main.rs"), "main");
        assert_eq!(module("src.rs"), "src");
    }

    #[test]
    fn current_and_root_directories_are_not_modules() {
        assert_eq!(module("./tests/cli.rs"), "tests::cli");
        assert_eq!(module("./src/a.rs"), "a");
    }

    #[test]
    fn crate_files_outside_src_are_named_by_their_path() {
        assert_eq!(module("tests/cli.rs"), "tests::cli");
        assert_eq!(module("tests/common/mod.rs"), "tests::common");
        assert_eq!(module("benches/mod.rs"), "benches");
    }
}
