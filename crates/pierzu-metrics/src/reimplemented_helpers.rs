//! Reimplemented helpers: a function that a change adds although its base has one that is nearly the same. Functions
//! are compared by the shingles of five tokens of their bodies, with literals, types and the names of parameters,
//! locals and type parameters replaced as for renamed clones, so the measure is the share of the shingles that both
//! have: a template and its copy for one named type are alike. Every other name, and a built-in type, is compared as
//! written: two functions of the same shape that call other functions, or map the values of other enums, do other
//! work. Only a comparison with a base reports it.

use crate::clones::{self, blanked_in, within};
use crate::fake_implementations::may_override_unseen;
use crate::presence::{LineMatch, numbered_findings};
use pierzu_core::{
    AnalyzedFile, Ctx, Finding, Metric, RepoPath, Scope, Severity, Unit, UnitKind, new_functions,
    shared_parts, without_number,
};
use pierzu_lang::{
    Language, Placeholder, Stream, Token, file_tokens, language_named, renamable_name_starts,
};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::LazyLock;

pub struct ReimplementedHelpers;

const MIN_SIMILARITY_PERCENT: usize = 75;
const MIN_TOKENS: usize = 30;
const SHINGLE_TOKENS: usize = 5;

impl Metric for ReimplementedHelpers {
    fn id(&self) -> &'static str {
        "reimplemented_helpers"
    }

    fn hint(&self) -> &'static str {
        "Call the existing function, with what differs as a parameter, instead of adding a near copy of it."
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::CrossFile
    }

    fn reads_the_base(&self) -> bool {
        true
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let Some(base) = ctx.base_files else {
            return Vec::new();
        };
        let added = new_functions(base, ctx.all_files);
        let added: Vec<Body> = added
            .chunk_by(|(one, _), (other, _)| std::ptr::eq(*one, *other))
            .flat_map(|functions| {
                let file = functions[0].0;
                bodies(file, functions.iter().map(|&(_, unit)| unit))
            })
            .filter(|body| !may_override_unseen(body.language, body.file, body.unit, ctx))
            .collect();
        if added.is_empty() {
            return Vec::new();
        }
        let languages: HashSet<&str> = added.iter().map(|body| body.language.name()).collect();
        let existing: Vec<Body> = ctx
            .all_files
            .par_iter()
            .filter(|file| languages.contains(file.parsed().language()))
            .flat_map_iter(|file| existing_functions(file, base))
            .collect();
        let mut blocks = Blocks::default();
        added
            .iter()
            .filter_map(|body| self.finding(body, &existing, &mut blocks))
            .collect()
    }
}

impl ReimplementedHelpers {
    /// On the most similar existing function; none when a clone metric already puts the new one in a group with one of
    /// those that are similar.
    fn finding<'a>(
        &self,
        added: &Body<'a>,
        existing: &[Body<'a>],
        blocks: &mut Blocks<'a>,
    ) -> Option<Finding> {
        let near: Vec<(&Body, Similarity)> = existing
            .iter()
            .filter(|existing| existing.language.name() == added.language.name())
            .filter_map(|existing| Some((existing, added.similarity(existing)?)))
            .collect();
        let (closest, similarity) =
            near.iter().copied().reduce(
                |best, next| {
                    if next.1.is_above(best.1) { next } else { best }
                },
            )?;
        let blocks_of_added = blocks.of(added).clone();
        let mut is_a_clone =
            |existing: &Body<'a>| !blocks.of(existing).is_disjoint(&blocks_of_added);
        if near.iter().any(|(existing, _)| is_a_clone(existing)) {
            return None;
        }
        let message = format!(
            "looks like `{}` ({}:{}, {}% similar); reuse it",
            closest.unit.name,
            closest.file.path(),
            closest.unit.name_line,
            similarity.percent()
        );
        let found = LineMatch {
            line: added.unit.name_line,
            key: "near copy",
            severity: Severity::Info,
            message,
        };
        numbered_findings(self, added.file, added.unit, vec![found]).pop()
    }
}

/// The functions of `file` in the change that its base already had, in the file with the same path and under the same
/// name, as they are now: a function whose body moved into a new one is not similar to it any more.
fn existing_functions<'a>(file: &'a AnalyzedFile, base: &[AnalyzedFile]) -> Vec<Body<'a>> {
    let Some(before) = AnalyzedFile::position(base, file.path()).map(|at| &base[at]) else {
        return Vec::new();
    };
    let Some(language) = language_named(before.parsed().language()) else {
        return Vec::new();
    };
    let names: HashSet<&str> = before
        .units()
        .iter()
        .filter(|unit| is_compared(language, before, unit))
        .map(|unit| without_number(&unit.name))
        .collect();
    let functions = file.units().iter();
    bodies(
        file,
        functions.filter(|unit| names.contains(without_number(&unit.name))),
    )
}

/// A function that can be compared: production code without parse errors that does not implement a method that other
/// code declares.
fn is_compared(language: &dyn Language, file: &AnalyzedFile, unit: &Unit) -> bool {
    let source = file.parsed().source();
    unit.kind == UnitKind::Function
        && file.is_measurable(unit)
        && !language
            .syntax()
            .implements_an_interface(file.node(unit), source)
}

/// By file, the blocks of each function that the clone metrics compare. A file is read only when a function of it is
/// similar to a new one.
#[derive(Default)]
struct Blocks<'a> {
    of_files: HashMap<&'a RepoPath, HashMap<&'a str, HashSet<clones::Hash>>>,
}

impl<'a> Blocks<'a> {
    fn of(&mut self, body: &Body<'a>) -> &HashSet<clones::Hash> {
        static NONE: LazyLock<HashSet<clones::Hash>> = LazyLock::new(HashSet::new);
        let file = body.file;
        let of_file = self
            .of_files
            .entry(file.path())
            .or_insert_with(|| clones::blocks_by_function(file));
        of_file.get(body.unit.name.as_str()).unwrap_or(&NONE)
    }
}

/// The bodies of those of `functions` of `file` that can be compared, with enough tokens. The file is tokenized once.
fn bodies<'a>(file: &'a AnalyzedFile, functions: impl Iterator<Item = &'a Unit>) -> Vec<Body<'a>> {
    let Some(language) = language_named(file.parsed().language()) else {
        return Vec::new();
    };
    let mut functions = functions
        .filter(|unit| is_compared(language, file, unit))
        .peekable();
    if functions.peek().is_none() {
        return Vec::new();
    }
    let tokens = file_tokens(language, file.parsed());
    functions
        .filter_map(|unit| Body::of(file, unit, language, &tokens))
        .collect()
}

/// A function's body as it is compared: its shingles, each the hash of five tokens in a row, sorted. A repeated shingle
/// counts each time, so that ten similar statements are not like two.
struct Body<'a> {
    file: &'a AnalyzedFile,
    unit: &'a Unit,
    language: &'static dyn Language,
    shingles: Vec<u64>,
}

impl<'a> Body<'a> {
    /// `None` for a function without a body or with fewer than the tokens needed; `tokens` are those of the file.
    fn of(
        file: &'a AnalyzedFile,
        unit: &'a Unit,
        language: &'static dyn Language,
        tokens: &[Token],
    ) -> Option<Self> {
        let parsed = file.parsed();
        let body = file.node(unit).child_by_field_name("body")?;
        let tokens = within(tokens, &body.byte_range());
        if tokens.len() - blanked_in(parsed, &body.byte_range()) < MIN_TOKENS {
            return None;
        }
        let own_path: Vec<&str> = without_number(&unit.name).split("::").collect();
        let renamable =
            renamable_name_starts(language, file.node(unit), &own_path, parsed.source());
        let hashes: Vec<u64> = tokens
            .iter()
            .map(|token| {
                let is_kept_name = token.placeholder == Some(Placeholder::Name)
                    && !renamable.contains(&token.start);
                let stream = if is_kept_name {
                    Stream::Exact
                } else {
                    Stream::Normalized
                };
                hash(&token.parts(stream))
            })
            .collect();
        let mut shingles: Vec<u64> = hashes
            .windows(SHINGLE_TOKENS)
            .map(|run| hash(&run))
            .collect();
        shingles.sort_unstable();
        Some(Self {
            file,
            unit,
            language,
            shingles,
        })
    }

    /// `None` below the similarity that makes a near copy. Two sets cannot share more than the smaller one has, so bodies
    /// whose sizes differ too much are not compared.
    fn similarity(&self, other: &Body) -> Option<Similarity> {
        let (small, large) = if self.shingles.len() <= other.shingles.len() {
            (&self.shingles, &other.shingles)
        } else {
            (&other.shingles, &self.shingles)
        };
        if !is_near(small.len(), large.len()) {
            return None;
        }
        let shared = shared_parts(small, large);
        let all = small.len() + large.len() - shared;
        Some(Similarity { shared, all })
            .filter(|similarity| is_near(similarity.shared, similarity.all))
    }
}

fn is_near(part: usize, whole: usize) -> bool {
    part * 100 >= whole * MIN_SIMILARITY_PERCENT
}

fn hash(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// The shingles that two bodies share, of all that either has.
#[derive(Debug, Clone, Copy)]
struct Similarity {
    shared: usize,
    all: usize,
}

impl Similarity {
    /// Rounded down, so that a near copy just below a hundred is not shown as an equal one.
    fn percent(self) -> usize {
        self.shared * 100 / self.all
    }

    fn is_above(self, other: Self) -> bool {
        self.shared * other.all > other.shared * self.all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{analyzed, registry_of};
    use pierzu_core::{run_metrics, run_metrics_with_base};
    use pierzu_lang::{Cpp, Rust};

    const TOTAL: &str = "pub fn total(items: &[u32], discount: u32) -> u32 {
    let mut sum = 0;
    for item in items {
        if *item > 100 {
            sum += item / 2;
        } else {
            sum += item * 2;
        }
    }
    if sum > discount {
        sum -= discount;
    }
    let floor = discount / 4;
    if sum < floor {
        sum = floor;
    }
    sum + sum / 10
}
";

    fn named(source: &str, name: &str) -> String {
        source.replacen("total(", &format!("{name}("), 1)
    }

    /// `total` with one operator changed.
    fn near_copy(name: &str) -> String {
        named(TOTAL, name).replace("sum + sum / 10", "sum - sum / 10")
    }

    fn messages(
        language: &dyn Language,
        base: &[(&str, &str)],
        change: &[(&str, &str)],
    ) -> Vec<String> {
        let (base, change) = (analyzed(language, base), analyzed(language, change));
        let registry = registry_of(ReimplementedHelpers);
        let findings = run_metrics_with_base(&registry, &change, Some(&base));
        let described = findings.iter().map(|finding| {
            format!(
                "{}:{} {} {}: {}",
                finding.file(),
                finding.line(),
                finding.severity().as_str(),
                finding.unit(),
                finding.message()
            )
        });
        described.collect()
    }

    fn rust(base: &str, change: &str) -> Vec<String> {
        messages(&Rust, &[("a.rs", base)], &[("a.rs", change)])
    }

    #[test]
    fn similarity_is_the_share_of_the_shingles_that_both_bodies_have() {
        let similarity = Similarity {
            shared: 87,
            all: 100,
        };
        assert_eq!(similarity.percent(), 87);
        assert_eq!(Similarity { shared: 2, all: 3 }.percent(), 66);
        assert!(similarity.is_above(Similarity { shared: 4, all: 5 }));
        assert!(is_near(75, 100) && !is_near(74, 100));
        assert!(is_near(3, 4) && !is_near(2, 3));
    }

    #[test]
    fn bodies_of_very_different_sizes_are_not_compared() {
        let files = analyzed(&Rust, &[("a.rs", TOTAL)]);
        let functions = files[0].units().iter().skip(1);
        let body = bodies(&files[0], functions).pop().unwrap();
        assert_eq!(body.similarity(&body).unwrap().percent(), 100);
        let prefix = |percent: usize| Body {
            shingles: body.shingles[..body.shingles.len() * percent / 100].to_vec(),
            ..body
        };
        assert!(body.similarity(&prefix(74)).is_none());
        assert!(body.similarity(&prefix(76)).is_some());
    }

    #[test]
    fn a_new_near_copy_of_an_existing_function_is_reported_at_its_name() {
        let change = format!("{TOTAL}\n{}", near_copy("total_minus_tax"));
        assert_eq!(
            rust(TOTAL, &change),
            [
                "a.rs:20 Info a::total_minus_tax: looks like `a::total` (a.rs:1, 85% similar); reuse it"
            ]
        );
    }

    #[test]
    fn a_copy_three_quarters_similar_is_reported_and_one_less_similar_is_not() {
        let with_lines = |lines: &str| {
            let first = "let mut sum = 0;";
            let copy = near_copy("total_minus_tax").replacen(first, &format!("{first}{lines}"), 1);
            format!("{TOTAL}\n{copy}")
        };
        let found = rust(TOTAL, &with_lines("\n    let _ = 1;"));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("77% similar"), "{found:?}");
        assert!(rust(TOTAL, &with_lines("\n    let _ = 1;\n    let _ = 2;")).is_empty());
    }

    #[test]
    fn without_a_base_nothing_is_reported() {
        let change = format!("{TOTAL}\n{}", near_copy("total_minus_tax"));
        let files = analyzed(&Rust, &[("a.rs", &change)]);
        assert!(run_metrics(&registry_of(ReimplementedHelpers), &files).is_empty());
    }

    #[test]
    fn copies_that_a_clone_metric_reports_are_not_reported_again() {
        let exact = format!("{TOTAL}\n{}", named(TOTAL, "total_again"));
        assert!(rust(TOTAL, &exact).is_empty());
        let renamed = named(TOTAL, "total_renamed").replace("sum", "acc");
        assert!(rust(TOTAL, &format!("{TOTAL}\n{renamed}")).is_empty());
    }

    #[test]
    fn a_short_copy_is_not_reported_but_one_too_short_for_the_clone_metrics_is() {
        let short = "pub fn short(a: u32, b: u32) -> u32 {\n    if a > b { a - b + 1 } else { b - a + 2 }\n}\n";
        let copy = short.replace("short(", "short_again(");
        assert!(rust(short, &format!("{short}{copy}")).is_empty());
        let longer = "pub fn longer(a: u32, b: u32) -> u32 {
    let c = a * 2 + b;
    if a > b { a - b + c * 3 } else { b - a + c * 4 }
}
";
        let copy = longer.replace("longer(", "longer_again(");
        assert_eq!(
            rust(longer, &format!("{longer}{copy}")),
            [
                "a.rs:5 Info a::longer_again: looks like `a::longer` (a.rs:1, 100% similar); reuse it"
            ]
        );
    }

    #[test]
    fn a_function_that_is_not_new_is_not_reported() {
        let pair = format!("{TOTAL}\n{}", near_copy("total_minus_tax"));
        assert!(rust(&pair, &pair).is_empty());
        let edited = pair.replace("sum -= discount", "sum -= discount / 2");
        assert!(rust(&pair, &edited).is_empty());
        let renamed = pair.replace("total_minus_tax", "total_after_tax");
        assert!(rust(&pair, &renamed).is_empty());
        let moved = [("a.rs", TOTAL), ("b.rs", &near_copy("total_minus_tax"))];
        assert!(messages(&Rust, &[("a.rs", &pair)], &moved).is_empty());
    }

    #[test]
    fn a_body_moved_into_a_new_function_is_not_reported() {
        let wrapper = "pub fn total(items: &[u32], discount: u32) -> u32 {\n    total_with_tax(items, discount)\n}\n";
        let change = format!("{wrapper}\n{}", named(TOTAL, "total_with_tax"));
        assert!(rust(TOTAL, &change).is_empty());
    }

    #[test]
    fn trait_methods_are_not_compared() {
        let method = |of: &str| {
            let body = TOTAL.replace(
                "pub fn total(items: &[u32], discount: u32)",
                "fn total(&self, items: &[u32], discount: u32)",
            );
            format!("pub struct {of};\nimpl Priced for {of} {{\n{body}}}\n")
        };
        let base = format!(
            "pub trait Priced {{\n    fn total(&self, items: &[u32], discount: u32) -> u32;\n}}\n{}",
            method("A")
        );
        let change = format!(
            "{base}{}",
            method("B").replace("sum + sum / 10", "sum - sum / 10")
        );
        assert!(rust(&base, &change).is_empty());
    }

    #[test]
    fn a_function_moved_to_another_file_and_edited_is_not_new() {
        let pair = format!("{TOTAL}\n{}", near_copy("total_minus_tax"));
        let edited =
            near_copy("total_minus_tax").replace("sum -= discount;", "sum -= discount / 2;");
        let change = [("a.rs", TOTAL), ("b.rs", edited.as_str())];
        assert!(messages(&Rust, &[("a.rs", &pair)], &change).is_empty());
    }

    #[test]
    fn repeated_statements_count_each_time() {
        let calls = |count: usize| -> String {
            (0..count)
                .map(|n| format!("    if a > {n} {{ go(a, {n}); }}\n"))
                .collect()
        };
        let function =
            |name: &str, count: usize| format!("pub fn {name}(a: u8) {{\n{}}}\n", calls(count));
        let base = function("few", 8);
        let change = format!("{base}{}", function("many", 16));
        assert!(rust(&base, &change).is_empty());
    }

    #[test]
    fn a_function_that_the_change_deletes_is_not_offered() {
        assert!(rust(TOTAL, &near_copy("total_minus_tax")).is_empty());
    }

    #[test]
    fn test_code_is_left_out_on_both_sides() {
        let in_tests = |code: &str| format!("#[cfg(test)]\nmod tests {{\n{code}}}\n");
        let test_copy = in_tests(&near_copy("total_minus_tax"));
        assert!(rust(TOTAL, &format!("{TOTAL}\n{test_copy}")).is_empty());
        let helper = in_tests(TOTAL);
        let change = format!("{helper}\n{}", near_copy("total_minus_tax"));
        assert!(rust(&helper, &change).is_empty());
    }

    #[test]
    fn the_most_similar_function_is_named() {
        let farther = named(TOTAL, "farther").replace("sum -= discount;", "sum -= discount * 2;");
        let base = format!("{farther}\n{TOTAL}");
        let change = format!("{base}\n{}", near_copy("total_minus_tax"));
        let found = rust(&base, &change);
        assert_eq!(found.len(), 1);
        assert!(
            found[0].contains("looks like `a::total` (a.rs:20,"),
            "{found:?}"
        );
    }

    const CPP_TOTAL: &str = "#include <vector>
int total(const std::vector<int>& items, int discount) {
    int sum = 0;
    for (int item : items) {
        if (item > 100) {
            sum += item / 2;
        } else {
            sum += item * 2;
        }
    }
    if (sum > discount) {
        sum -= discount;
    }
    int floor = discount / 4;
    if (sum < floor) {
        sum = floor;
    }
    return sum + sum / 10;
}
";

    #[test]
    fn a_cpp_near_copy_in_another_file_is_reported() {
        let copy = CPP_TOTAL
            .replace("total(", "total_minus_tax(")
            .replace("sum + sum / 10", "sum - sum / 10");
        let found = messages(
            &Cpp,
            &[("a.cpp", CPP_TOTAL)],
            &[("a.cpp", CPP_TOTAL), ("b.cpp", &copy)],
        );
        assert_eq!(
            found,
            ["b.cpp:2 Info total_minus_tax: looks like `total` (a.cpp:2, 87% similar); reuse it"]
        );
    }

    fn of_object(name: &str, member: &str) -> String {
        format!(
            "template <typename Object>
unsigned long {name}(Object& object) {{
  if constexpr (requires {{ object.{member}(); }}) {{
    return object.{member}();
  }} else {{
    return 0;
  }}
}}
"
        )
    }

    #[test]
    fn functions_of_the_same_shape_that_call_other_functions_are_not_copies() {
        let base = of_object("fragmented_of", "fragmented");
        let change = format!(
            "{base}{}",
            of_object("remote_errors_of", "take_remote_errors")
        );
        assert!(messages(&Cpp, &[("a.hpp", &base)], &[("a.hpp", &change)]).is_empty());
        let files = analyzed(&Cpp, &[("a.hpp", &change)]);
        let compared = bodies(&files[0], files[0].units().iter());
        assert_eq!(compared.len(), 2);
        assert!(compared[0].similarity(&compared[1]).is_none());
    }

    #[test]
    fn a_near_copy_that_calls_the_same_functions_is_reported() {
        let with_calls = CPP_TOTAL
            .replace("sum -= discount;", "sum = reduce(sum, discount);")
            .replace("sum = floor;", "sum = raise(sum, floor);");
        let copy = with_calls
            .replace("#include <vector>\n", "")
            .replace("total(", "total_minus_tax(")
            .replace("sum + sum / 10", "sum - sum / 10");
        let found = messages(
            &Cpp,
            &[("a.cpp", &with_calls)],
            &[("a.cpp", &format!("{with_calls}{copy}"))],
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("looks like `total`"), "{found:?}");
    }

    #[test]
    fn a_copy_that_calls_itself_by_its_new_name_is_reported() {
        let recursive = TOTAL.replace("sum + sum / 10", "sum + total(&items[1..], discount)");
        let copy = named(&recursive, "total_minus_tax")
            .replace("total(&items", "total_minus_tax(&items")
            .replace("sum -= discount;", "sum -= discount + 1;");
        let found = rust(&recursive, &format!("{recursive}\n{copy}"));
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn rust_functions_of_the_same_shape_that_call_other_methods_are_not_copies() {
        let function = |name: &str, method: &str| {
            format!(
                "pub fn {name}(store: &Store, key: u32) -> u32 {{
    if store.has(key) {{
        store.{method}(key) + Store::{method}(key) + key * 2
    }} else {{
        0
    }}
}}
"
            )
        };
        let base = function("size_of", "size");
        let change = format!("{base}{}", function("age_of", "age"));
        assert!(rust(&base, &change).is_empty());
        let files = analyzed(&Rust, &[("a.rs", &change)]);
        assert_eq!(bodies(&files[0], files[0].units().iter()).len(), 2);
    }

    #[test]
    fn a_new_cpp_overload_is_not_new_wherever_it_is() {
        let overload = CPP_TOTAL
            .replace("#include <vector>\n", "")
            .replace("int discount)", "long discount)")
            .replace("sum + sum / 10", "sum - sum / 10");
        let after = format!("{CPP_TOTAL}{overload}");
        let before = CPP_TOTAL.replacen("int total(", &format!("{overload}int total("), 1);
        for change in [after, before] {
            assert!(messages(&Cpp, &[("a.cpp", CPP_TOTAL)], &[("a.cpp", &change)]).is_empty());
        }
    }

    #[test]
    fn a_cpp_member_defined_outside_its_class_is_not_compared_unless_it_is_plain() {
        let class = |head: &str, member: &str| {
            format!(
                "struct {head} {{\n    int total(const std::vector<int>& items, int discount) const{member};\n}};\n"
            )
        };
        let defined_in_b = CPP_TOTAL
            .replace("#include <vector>\n", "")
            .replace("int total(", "int B::total(")
            .replace("int discount) {", "int discount) const {")
            .replace("sum + sum / 10", "sum - sum / 10");
        let base = format!(
            "{CPP_TOTAL}struct Priced {{\n    virtual ~Priced() = default;\n    \
             virtual int total(const std::vector<int>& items, int discount) const = 0;\n}};\n"
        );
        let with = |class_b: String| {
            let change = format!("{base}{class_b}{defined_in_b}");
            messages(&Cpp, &[("a.cpp", &base)], &[("a.cpp", &change)])
        };
        assert!(with(class("B : Priced", " override")).is_empty());
        assert_eq!(with(class("B", "")).len(), 1);
    }

    #[test]
    fn cpp_overrides_are_not_compared() {
        let method = |class: &str| {
            let body = CPP_TOTAL
                .replace("#include <vector>\n", "")
                .replace("int total(", "    int total(")
                .replace("int discount) {", "int discount) const override {");
            format!("struct {class} : Priced {{\n{body}}};\n")
        };
        let base = format!(
            "#include <vector>\nstruct Priced {{\n    virtual ~Priced() = default;\n    \
             virtual int total(const std::vector<int>& items, int discount) const = 0;\n}};\n{}",
            method("A")
        );
        let change = format!(
            "{base}{}",
            method("B").replace("sum + sum / 10", "sum - sum / 10")
        );
        assert!(messages(&Cpp, &[("a.cpp", &base)], &[("a.cpp", &change)]).is_empty());
    }

    const TO_COLOR_FORMAT: &str = "pub fn to_color_format(format: VkFormat) -> ColorFormat {
    match format {
        VkFormat::B8g8r8a8Unorm => ColorFormat::Bgra8,
        VkFormat::R8g8b8a8Unorm => ColorFormat::Rgba8,
        VkFormat::B8g8r8a8Srgb => ColorFormat::Bgra8Srgb,
        VkFormat::R8g8b8a8Srgb => ColorFormat::Rgba8Srgb,
        _ => ColorFormat::Unknown,
    }
}
";

    const BUILTIN_PAIR: &str = "pub fn builtin_pair(set: ShaderSet) -> ShaderPair {
    match set {
        ShaderSet::Flat => ShaderPair::FlatColor,
        ShaderSet::Textured => ShaderPair::Texture,
        ShaderSet::Lit => ShaderPair::Lighting,
        ShaderSet::Shadow => ShaderPair::ShadowMap,
        _ => ShaderPair::Fallback,
    }
}
";

    const CPP_TO_COLOR_FORMAT: &str = "ColorFormat to_color_format(VkFormat format) {
    switch (format) {
    case VK_FORMAT_B8G8R8A8_UNORM: return ColorFormat::Bgra8;
    case VK_FORMAT_R8G8B8A8_UNORM: return ColorFormat::Rgba8;
    case VK_FORMAT_B8G8R8A8_SRGB: return ColorFormat::Bgra8Srgb;
    case VK_FORMAT_R8G8B8A8_SRGB: return ColorFormat::Rgba8Srgb;
    default: return ColorFormat::Unknown;
    }
}
";

    const CPP_BUILTIN_PAIR: &str = "ShaderPair builtin_pair(ShaderSet set) {
    switch (set) {
    case SHADER_SET_FLAT: return ShaderPair::FlatColor;
    case SHADER_SET_TEXTURED: return ShaderPair::Texture;
    case SHADER_SET_LIT: return ShaderPair::Lighting;
    case SHADER_SET_SHADOW: return ShaderPair::ShadowMap;
    default: return ShaderPair::Fallback;
    }
}
";

    #[test]
    fn mapping_switches_over_different_enums_are_not_copies() {
        let change = format!("{TO_COLOR_FORMAT}{BUILTIN_PAIR}");
        assert!(rust(TO_COLOR_FORMAT, &change).is_empty());
        let change = format!("{CPP_TO_COLOR_FORMAT}{CPP_BUILTIN_PAIR}");
        let found = messages(
            &Cpp,
            &[("a.cpp", CPP_TO_COLOR_FORMAT)],
            &[("a.cpp", &change)],
        );
        assert!(found.is_empty(), "{found:?}");
    }

    /// `total` with other names for its parameters and locals, and one operator changed.
    fn with_renamed_locals(source: &str) -> String {
        source
            .replace("items", "entries")
            .replace("discount", "rebate")
            .replace("sum", "amount")
            .replace("item", "entry")
            .replace("floor", "minimum")
            .replace("amount + amount / 10", "amount - amount / 10")
    }

    #[test]
    fn a_copy_that_renames_only_its_locals_and_parameters_is_reported() {
        let renamed = with_renamed_locals(&named(TOTAL, "total_minus_tax"));
        let found = rust(TOTAL, &format!("{TOTAL}\n{renamed}"));
        assert_eq!(found.len(), 1, "{found:?}");
        let copy = with_renamed_locals(&CPP_TOTAL.replace("total(", "total_minus_tax("));
        let found = messages(
            &Cpp,
            &[("a.cpp", CPP_TOTAL)],
            &[("a.cpp", CPP_TOTAL), ("b.cpp", &copy)],
        );
        assert_eq!(found.len(), 1, "{found:?}");
    }

    const RANKING: &str = "pub struct Ranking<T> {
    items: Vec<T>,
}

impl<T: PartialOrd + Copy> Ranking<T> {
    pub fn largest(&self, floor: T) -> T {
        let mut best: T = floor;
        for item in &self.items {
            let value: T = *item;
            if value > best {
                best = value;
            }
        }
        let result: T = best;
        result
    }
}
";

    const CPP_LARGEST: &str = "#include <vector>
template <typename T>
T largest(const std::vector<T>& items, T floor) {
    T best = floor;
    for (const T& item : items) {
        T value = item;
        if (value > best) {
            best = value;
        }
    }
    T result = best;
    return result;
}
";

    /// Renamed `largest_above`, with one operator changed.
    fn largest_above(largest: String) -> String {
        largest
            .replace("largest", "largest_above")
            .replace("value > best", "value >= best")
    }

    /// The `impl` of `RANKING`, with `T` renamed by `rename`.
    fn ranking_copy(rename: impl Fn(&str) -> String) -> String {
        let (_, implementation) = RANKING.split_once("impl").unwrap();
        largest_above(rename(&format!("impl{implementation}")))
    }

    /// `CPP_LARGEST` without the line of its template, with `T` renamed `type_name`.
    fn cpp_largest_for(type_name: &str, template: &str) -> String {
        let copy = CPP_LARGEST
            .replace("template <typename T>\n", template)
            .replace("T ", &format!("{type_name} "))
            .replace("T&", &format!("{type_name}&"))
            .replace("<T>", &format!("<{type_name}>"));
        largest_above(copy)
    }

    fn cpp_reported(copy: &str) -> Vec<String> {
        messages(
            &Cpp,
            &[("a.cpp", CPP_LARGEST)],
            &[("a.cpp", CPP_LARGEST), ("b.cpp", copy)],
        )
    }

    #[test]
    fn a_copy_that_renames_only_its_type_parameters_is_reported() {
        let copy = ranking_copy(|text| text.replace('T', "Item"));
        let found = rust(RANKING, &format!("{RANKING}\n{copy}"));
        assert_eq!(found.len(), 1, "{found:?}");
        let found = cpp_reported(&cpp_largest_for("Value", "template <class Value>\n"));
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn a_copy_of_a_generic_helper_for_one_type_is_reported() {
        let copy = ranking_copy(|text| {
            text.replace("<T: PartialOrd + Copy>", "")
                .replace("Ranking<T>", "Scores")
                .replace('T', "Score")
        });
        let change =
            format!("{RANKING}\npub struct Scores {{\n    items: Vec<Score>,\n}}\n\n{copy}");
        let found = rust(RANKING, &change);
        assert_eq!(found.len(), 1, "{found:?}");
        let found = cpp_reported(&cpp_largest_for("Score", ""));
        assert_eq!(found.len(), 1, "{found:?}");
    }

    /// The real case: a helper for every pool, and a copy of it for the pool of meshes.
    const CPP_CREATE_WITH_SLOTS: &str = "template <typename Owner, typename T, typename HandleType, typename... Parts>
Expected<Owner> create_with_slots(core::AllocatorRef allocator, std::uint32_t capacity, const Parts&... parts) noexcept {
    Expected<core::ResourcePool<T, HandleType>> slots = core::ResourcePool<T, HandleType>::create(allocator, capacity);
    if (!slots) {
        return Unexpected{slots.error()};
    }
    return Owner(parts..., std::move(slots).value());
}
";

    const CPP_CREATE_MESH_STORE: &str = "Expected<MeshStore> create_mesh_store(Resources& resources, const BuiltinShaders& shaders,
                                     core::AllocatorRef allocator, std::uint32_t max_meshes) noexcept {
    Expected<core::ResourcePool<Mesh, MeshHandle>> meshes = core::ResourcePool<Mesh, MeshHandle>::create(allocator, max_meshes);
    if (!meshes) {
        return Unexpected{meshes.error()};
    }
    return MeshStore(resources, shaders, std::move(meshes).value());
}
";

    #[test]
    fn a_copy_of_a_template_helper_for_one_pool_is_reported() {
        let found = messages(
            &Cpp,
            &[("a.cpp", CPP_CREATE_WITH_SLOTS)],
            &[
                ("a.cpp", CPP_CREATE_WITH_SLOTS),
                ("b.cpp", CPP_CREATE_MESH_STORE),
            ],
        );
        assert_eq!(found.len(), 1, "{found:?}");
    }
}
