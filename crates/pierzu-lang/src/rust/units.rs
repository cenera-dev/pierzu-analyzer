//! Function units of a Rust file and their qualified names.

use super::attributes::attribute_items_above;
use crate::paths::{file_name_only, normalize};
use crate::walk::{Visit, collapsed_text, qualified, walk_scopes};
use pierzu_core::{ParsedFile, Unit};
use std::path::{Component, Path, PathBuf};
use tree_sitter::Node;

/// Every `function_item` (free functions, methods, trait default methods, nested functions), in source order.
/// Trait method signatures have no body and are not units; closures are part of their function. Macro bodies are
/// opaque token trees, so functions written inside a macro are not seen.
pub(super) fn function_units(file: &ParsedFile) -> Vec<Unit> {
    let names = Names {
        source: file.source(),
    };
    let mut units = Vec::new();
    let scope = module_path(file.name_path());
    walk_scopes(file.tree().root_node(), scope, |node, scope| {
        let field = |name| node.child_by_field_name(name);
        match node.kind() {
            "function_item" => {
                let Some(name_node) = field("name") else {
                    return Visit::descend(node);
                };
                let name = names.identifier(name_node);
                units.push(Unit::function(
                    qualified(scope, &name),
                    first_attribute(node).unwrap_or(node),
                    node,
                    name_node,
                ));
                Visit::enter(vec![name], node)
            }
            // A `mod x;` declaration has no body and adds nothing. A body whose owner has no readable name (code the
            // parser had to recover from) is still walked, without an extra scope, so its functions stay units.
            "mod_item" | "trait_item" => Visit {
                scope: field("name")
                    .map(|name| names.identifier(name))
                    .into_iter()
                    .collect(),
                inside: field("body"),
            },
            "impl_item" => Visit {
                scope: names.impl_name(node).into_iter().collect(),
                inside: field("body"),
            },
            _ => Visit::descend(node),
        }
    });
    units
}

struct Names<'a> {
    source: &'a str,
}

/// The text of a type name before and after the type that is inside it.
#[derive(Default)]
struct Around {
    before: String,
    after: String,
}

impl Around {
    fn wrap(&mut self, before: &str, after: &str) {
        self.before.push_str(before);
        self.after.insert_str(0, after);
    }
}

enum InsideType<'tree> {
    Next(Node<'tree>),
    Innermost(String),
}

impl Names<'_> {
    /// `Parser` for an inherent impl, `<Parser as Display>` for a trait impl; generic arguments are dropped.
    fn impl_name(&self, node: Node) -> Option<String> {
        let self_type = self.type_name(node.child_by_field_name("type")?);
        Some(match node.child_by_field_name("trait") {
            Some(trait_type) => format!("<{self_type} as {}>", self.type_name(trait_type)),
            None => self_type,
        })
    }

    /// A type as written (paths like `super::X` are not resolved), without generic arguments or lifetimes:
    /// `Foo<T>` → `Foo`, `a::B<'a>` → `a::B`, `&mut Foo<T>` → `&mut Foo`, `dyn Shape` → `<dyn Shape>` (the
    /// form Rust paths use for it).
    ///
    /// Written as a loop that goes into the type, not as a recursion: a type can be nested as deep as the nesting limit.
    fn type_name(&self, mut node: Node) -> String {
        let mut around = Around::default();
        let innermost = loop {
            match self.inside_type(node, &mut around) {
                InsideType::Next(inner) => node = inner,
                InsideType::Innermost(name) => break name,
            }
        };
        format!("{}{innermost}{}", around.before, around.after)
    }

    /// What `node` adds to the name around the type inside it.
    fn inside_type<'tree>(&self, node: Node<'tree>, around: &mut Around) -> InsideType<'tree> {
        let field = |name| node.child_by_field_name(name);
        let inner = match node.kind() {
            "generic_type" => field("type"),
            "scoped_type_identifier" | "scoped_identifier" => {
                return match (field("path"), field("name")) {
                    (Some(path), Some(name)) => {
                        around.wrap("", &format!("::{}", self.identifier(name)));
                        InsideType::Next(path)
                    }
                    (None, Some(name)) => InsideType::Innermost(self.identifier(name)),
                    _ => InsideType::Innermost(self.text(node)),
                };
            }
            "reference_type" => {
                let mutable = has_child(node, "mutable_specifier");
                around.wrap(if mutable { "&mut " } else { "&" }, "");
                let inner = field("type");
                return inner
                    .map_or_else(|| InsideType::Innermost(String::new()), InsideType::Next);
            }
            "dynamic_type" => field("trait").inspect(|_| around.wrap("<dyn ", ">")),
            "type_identifier" | "identifier" => {
                return InsideType::Innermost(self.identifier(node));
            }
            _ => None,
        };
        inner.map_or_else(|| InsideType::Innermost(self.text(node)), InsideType::Next)
    }

    /// A name without its raw-identifier prefix (`r#match` → `match`), so `#` only ever starts a `#N` suffix.
    fn identifier(&self, node: Node) -> String {
        let text = &self.source[node.byte_range()];
        text.strip_prefix("r#").unwrap_or(text).to_string()
    }

    fn text(&self, node: Node) -> String {
        collapsed_text(self.source, node)
    }
}

/// The earliest `#[...]` above `item`.
fn first_attribute(item: Node) -> Option<Node> {
    attribute_items_above(item).last()
}

fn has_child(node: Node, kind: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|child| child.kind() == kind)
}

/// `path` relative to the nearest crate directory above it (one whose `Cargo.toml` has a `package` table; a
/// workspace-only manifest is not a crate), searching no higher than `project_root`. Just the file name when no
/// crate contains it, so the result never holds `..` or an absolute prefix.
pub(super) fn crate_relative_path(path: &Path, project_root: &Path) -> PathBuf {
    let file_name = || file_name_only(path);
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

/// Whether the file at this crate-relative path is a crate root, where inner attributes apply to the whole crate:
/// `src/lib.rs`, `src/main.rs` and binaries. `src/mod.rs` is named `crate` too but is a module.
pub(super) fn is_crate_root(path: &Path) -> bool {
    module_path(path) == ["crate"] && path.file_stem().is_some_and(|stem| stem != "mod")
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
        let file = crate::parse::parse_without_limits(&Rust, "src/lib.rs", source)
            .with_name_path(PathBuf::from("src/lib.rs"));
        let names: Vec<String> = function_units(&file)
            .into_iter()
            .map(|unit| unit.name)
            .collect();
        assert_eq!(names, ["crate::outer", "crate::outer::inner"]);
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
