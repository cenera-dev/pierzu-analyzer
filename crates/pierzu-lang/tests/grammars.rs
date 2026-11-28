//! The pinned grammars load with the pinned tree-sitter and parse realistic Rust and C++ cleanly.

use tree_sitter::{Language, Parser};

/// Loading a grammar fails if it was built for another tree-sitter ABI; parsing the samples below without
/// ERROR nodes checks that the pinned grammar versions handle the syntax Pierzu relies on.
fn assert_parses_cleanly(language: Language, source: &str) {
    let mut parser = Parser::new();
    assert!(
        parser.set_language(&language).is_ok(),
        "grammar was built for another tree-sitter ABI"
    );
    let tree = parser.parse(source, None);
    assert!(
        tree.is_some_and(|t| !t.root_node().has_error()),
        "sample has parse errors"
    );
}

const RUST_SAMPLE: &str = r#"
use std::collections::HashMap;
use std::fmt;

/// Doc comment.
#[derive(Debug, Clone, PartialEq)]
pub struct Cache<'a, T: Clone + Default> {
entries: HashMap<&'a str, T>,
}

impl<'a, T: Clone + Default> Cache<'a, T> {
pub fn get_or_insert(&mut self, key: &'a str) -> &T {
    self.entries.entry(key).or_default()
}
}

impl<T: Clone + Default + fmt::Debug> fmt::Display for Cache<'_, T> {
fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{:?}", self.entries)
}
}

pub trait Shape {
fn area(&self) -> f64;
fn describe(&self) -> String {
    format!("area {}", self.area())
}
}

async fn run(items: Vec<Option<i32>>) -> Result<i32, String> {
let total: i32 = items.iter().flatten().map(|x| x * 2).sum();
'outer: for i in 0..10 {
    match i {
        0 | 1 => continue 'outer,
        n if n > 5 => break 'outer,
        _ => {}
    }
}
let Some(first) = items.first().copied().flatten() else {
    return Err("empty".to_string());
};
if let Some(x) = items.get(1).copied().flatten() && x > first {
    return Ok(x);
}
unsafe { std::hint::unreachable_unchecked() };
Ok(total)
}

macro_rules! square {
($x:expr) => {
    $x * $x
};
}

#[cfg(test)]
mod tests {
#[test]
fn squares() {
    assert_eq!(square!(3), 9);
}
}
"#;

const CPP_SAMPLE: &str = r#"
#include <map>
#include <string>
#include <vector>

namespace geometry {

template <typename T>
concept Numeric = std::is_arithmetic_v<T>;

class Shape {
public:
virtual ~Shape() = default;
virtual double area() const = 0;
};

template <Numeric T>
class Rect final : public Shape {
public:
Rect(T w, T h) : w_(w), h_(h) {}
double area() const override { return static_cast<double>(w_ * h_); }

private:
T w_;
T h_;
};

}  // namespace geometry

auto total_area(const std::vector<std::unique_ptr<geometry::Shape>>& shapes) -> double {
double sum = 0.0;
for (const auto& s : shapes) {
    if (s && s->area() > 0) {
        sum += s->area();
    } else if (!s) {
        continue;
    }
}
auto square = [](double x) { return x * x; };
std::map<std::string, std::vector<int>> index;
switch (index.size()) {
    case 0: return square(sum);
    default: break;
}
return sum;
}
"#;

#[test]
fn rust_grammar_parses_realistic_code() {
    assert_parses_cleanly(tree_sitter_rust::LANGUAGE.into(), RUST_SAMPLE);
}

#[test]
fn cpp_grammar_parses_realistic_code() {
    assert_parses_cleanly(tree_sitter_cpp::LANGUAGE.into(), CPP_SAMPLE);
}
