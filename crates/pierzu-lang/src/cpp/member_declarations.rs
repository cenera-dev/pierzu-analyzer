//! The class that declares a C++ member defined outside it, looked up by the member's qualified name in every file of
//! the project, through an index of the project's classes built once per run.

use super::Cpp;
use super::constant_result::is_declared_virtual;
use super::names::Names;
use super::units::named_scope;
use crate::Language;
use crate::walk::{Visit, child_of_kind, walk_scopes};
use pierzu_core::{AnalyzedFile, Ctx, ParsedFile};
use std::collections::HashMap;
use tree_sitter::Node;

/// Where the classes of a run's C++ files are, by position in the run's files.
#[derive(Debug, Default)]
struct ClassFiles {
    /// The files that define a class or struct with a body and name it as a whole word, by the last name of the class's
    /// path, in file order.
    defining: HashMap<String, Vec<usize>>,
    /// The files that the parser could not read in full.
    unread: Vec<usize>,
}

impl ClassFiles {
    fn new(files: &[AnalyzedFile]) -> Self {
        let mut index = Self::default();
        let cpp_files = files
            .iter()
            .map(AnalyzedFile::parsed)
            .enumerate()
            .filter(|(_, file)| file.language() == Cpp.name());
        for (position, file) in cpp_files {
            if !file.is_fully_read() {
                index.unread.push(position);
            }
            walk_classes(file, |_, scope, own| {
                let Some(name) = own.last().or(scope.last()) else {
                    return;
                };
                let defining = index.defining.entry(name.clone()).or_default();
                if defining.last() != Some(&position)
                    && word_starts(file.source(), name).next().is_some()
                {
                    defining.push(position);
                }
            });
        }
        index
    }
}

/// A file that the parser could not read in full and that has the name after `class` or `struct` can hold another
/// definition of the class, as the parser misreads `class EXPORT Clock : public Base {..}` (an unknown export
/// macro): then the lookup gives up.
/// The index is built from `ctx.all_files` by the first lookup of a run, on one thread: it must not use rayon, whose
/// waiting workers could not run its tasks.
pub(super) fn declares_plain_member(qualified_name: &str, ctx: &Ctx) -> bool {
    let Some((class_name, member)) = qualified_name.rsplit_once("::") else {
        return false;
    };
    let class_path: Vec<&str> = class_name.split("::").collect();
    let short_name = class_name.rsplit("::").next().unwrap_or_default();
    let files = ctx.all_files;
    let slot = ctx.run_cache.slot::<ClassFiles>();
    let index = slot.get_or_init(|| ClassFiles::new(files));
    let file_at = |position: &usize| files.get(*position).map(AnalyzedFile::parsed);
    if index
        .unread
        .iter()
        .filter_map(file_at)
        .any(|file| may_define(file.source(), short_name))
    {
        return false;
    }
    let defining = index.defining.get(short_name).into_iter().flatten();
    let mut classes = defining.filter_map(file_at).flat_map(|file| {
        classes_named(file, &class_path)
            .into_iter()
            .map(move |class| (file, class))
    });
    match (classes.next(), classes.next()) {
        (Some((file, class)), None) => declares_plain(file, class, member),
        _ => false,
    }
}

/// Where `word` stands as a whole word: `Runner` in `Runner::run`, not in `TestRunner`.
fn word_starts<'a>(source: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    source
        .match_indices(word)
        .map(|(start, _)| start)
        .filter(move |&start| {
            let before = source[..start].chars().next_back();
            let after = source[start + word.len()..].chars().next();
            !before.is_some_and(is_word_character) && !after.is_some_and(is_word_character)
        })
}

/// `name` after `class` or `struct` in its statement, on its line or on one above.
fn may_define(source: &str, name: &str) -> bool {
    word_starts(source, name).any(|start| {
        let statement_start = source[..start]
            .rfind([';', '{', '}'])
            .map_or(0, |end| end + 1);
        source[statement_start..start]
            .split(|c: char| !is_word_character(c))
            .any(|word| matches!(word, "class" | "struct"))
    })
}

fn is_word_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Every class or struct with a body whose namespaces, enclosing classes and name are `path`.
fn classes_named<'file>(file: &'file ParsedFile, path: &[&str]) -> Vec<Node<'file>> {
    let mut found = Vec::new();
    walk_classes(file, |class, scope, own| {
        if scope
            .iter()
            .chain(own)
            .map(String::as_str)
            .eq(path.iter().copied())
        {
            found.push(class);
        }
    });
    found
}

/// Calls `found` with every class or struct with a body, the namespaces and classes around it, and the names it adds.
fn walk_classes<'file>(
    file: &'file ParsedFile,
    mut found: impl FnMut(Node<'file>, &[String], &[String]),
) {
    let names = Names::new(file.source());
    walk_scopes(
        file.tree().root_node(),
        Vec::new(),
        |node, scope| match node.kind() {
            kind @ ("namespace_definition"
            | "union_specifier"
            | "class_specifier"
            | "struct_specifier") => {
                let visit = named_scope(node, &names);
                let is_class = matches!(kind, "class_specifier" | "struct_specifier");
                if is_class && visit.inside.is_some() {
                    found(node, scope, &visit.scope);
                }
                visit
            }
            "function_definition" | "lambda_expression" => Visit::skip(),
            _ => Visit::descend(node),
        },
    );
}

/// A class with a base class can declare an override without `virtual` or `override`.
fn declares_plain(file: &ParsedFile, class: Node, member: &str) -> bool {
    let source = file.source();
    let Some(body) = class.child_by_field_name("body") else {
        return false;
    };
    if child_of_kind(class, "base_class_clause").is_some() {
        return false;
    }
    let names = Names::new(source);
    let mut declarations = member_declarations(body)
        .into_iter()
        .filter(|declaration| {
            declaration
                .child_by_field_name("declarator")
                .and_then(|declarator| names.declarator_name(declarator))
                .is_some_and(|(path, _)| path == [member])
        })
        .peekable();
    declarations.peek().is_some()
        && !declarations.any(|declaration| is_declared_virtual(declaration, source))
}

/// The declarations and definitions in a class body, also those behind `#if` and those of templates.
fn member_declarations(body: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut containers = vec![body];
    while let Some(container) = containers.pop() {
        let mut cursor = container.walk();
        for child in container.named_children(&mut cursor) {
            match child.kind() {
                "field_declaration" | "declaration" | "function_definition" => found.push(child),
                "template_declaration" => containers.push(child),
                kind if kind.starts_with("preproc_") => containers.push(child),
                _ => {}
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_source;
    use pierzu_core::{RepoPath, RunCache};

    fn files(sources: &[(&str, &str)]) -> Vec<AnalyzedFile> {
        sources
            .iter()
            .map(|(path, source)| {
                let parsed = parse_source(&Cpp, (*path).into(), (*source).to_owned()).unwrap();
                Cpp.analyze(RepoPath::new(path).unwrap(), parsed)
            })
            .collect()
    }

    fn declares_plain_member(qualified_name: &str, files: &[AnalyzedFile]) -> bool {
        super::declares_plain_member(qualified_name, &Ctx::of_run(files, &RunCache::default()))
    }

    #[test]
    fn one_index_answers_every_lookup_of_a_run() {
        let project = files(&[
            (
                "shop.hpp",
                "class Cart { int count(int kind); };
class Till { virtual int total(int x); };
",
            ),
            (
                "other.cpp",
                "class Shelf;
int f() { return 0; }
",
            ),
        ]);
        let run_cache = RunCache::default();
        let ctx = Ctx::of_run(&project, &run_cache);
        let lookup = |name| super::declares_plain_member(name, &ctx);
        assert!(lookup("Cart::count"));
        assert!(!lookup("Till::total"));
        assert!(!lookup("Shelf::size"));
        assert_eq!(
            run_cache
                .slot::<ClassFiles>()
                .get()
                .map(|index| index.defining.len()),
            Some(2)
        );
    }

    #[test]
    fn a_plain_member_of_a_class_without_base_is_found_in_another_file() {
        let header = "namespace a::b {\nclass Cart {\n  int count(int kind) const;\n  virtual int size(int x);\n#if X\n  template <class T> int add(T item);\n#endif\n};\n}\n";
        let project = files(&[
            ("cart.hpp", header),
            ("cart.cpp", "int f() { return 0; }\n"),
        ]);
        assert!(declares_plain_member("a::b::Cart::count", &project));
        assert!(declares_plain_member("a::b::Cart::add", &project));
        assert!(!declares_plain_member("a::b::Cart::size", &project));
        assert!(!declares_plain_member("a::b::Cart::missing", &project));
        assert!(!declares_plain_member("a::Cart::count", &project));
        assert!(!declares_plain_member("count", &project));
    }

    #[test]
    fn a_class_declared_twice_or_without_its_body_is_not_read() {
        let twice = files(&[
            ("a.hpp", "class Cart { int count(int kind); };\n"),
            ("b.hpp", "class Cart { int count(int kind); };\n"),
        ]);
        assert!(!declares_plain_member("Cart::count", &twice));
        let forward = files(&[("a.hpp", "class Cart;\n")]);
        assert!(!declares_plain_member("Cart::count", &forward));
        let unreadable = files(&[
            ("a.hpp", "class Cart { int count(int kind); };\n"),
            ("b.hpp", "class Cart : { int count(int kind) override; };\n"),
        ]);
        assert!(!declares_plain_member("Cart::count", &unreadable));
        let unreadable_use = files(&[
            ("a.hpp", "class Cart { int count(int kind); };\n"),
            ("main.cpp", "int main() { Cart cart; cart.count(1) +; }\n"),
        ]);
        assert!(declares_plain_member("Cart::count", &unreadable_use));
    }

    #[test]
    fn a_file_names_a_class_by_the_whole_word() {
        let starts = |source, word| word_starts(source, word).collect::<Vec<_>>();
        assert_eq!(starts("int Cart::f();", "Cart"), [4]);
        assert_eq!(starts("Cart", "Cart"), [0]);
        assert!(starts("class ShopCart; Carts _Cart Cart2", "Cart").is_empty());
        assert!(may_define("class EXPORT Cart : public Base {", "Cart"));
        assert!(may_define("class EXPORT\n    Cart : public Base {", "Cart"));
        assert!(!may_define("class Shop;\nCart cart;", "Cart"));
    }

    #[test]
    fn a_union_is_a_scope_of_its_classes() {
        let project = files(&[(
            "a.hpp",
            "union U { struct Inner { int f(int x); } s; };\nauto g = [] { struct Inner { int f(int x); }; };\n",
        )]);
        assert!(declares_plain_member("U::Inner::f", &project));
        assert!(!declares_plain_member("Inner::f", &project));
    }
}
