// Inherent impls, trait impls and traits.
use std::fmt;

pub struct Parser<'a, T> {
    input: &'a [T],
}

impl<'a, T: Clone> Parser<'a, T> {
    pub fn new(input: &'a [T]) -> Self {
        Self { input }
    }

    fn parse_expr(&mut self) {}
}

impl<T> fmt::Display for Parser<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "parser")
    }
}

impl<T> Iterator for Parser<'_, T>
where
    T: Copy,
{
    type Item = T;

    fn next(&mut self) -> Option<T> {
        None
    }
}

impl Default for crate::config::Config {
    fn default() -> Self {
        todo!()
    }
}

impl<'a> From<&'a str> for &'a mut Buffer {
    fn from(_: &'a str) -> Self {
        todo!()
    }
}

impl dyn Shape {
    fn describe_dyn(&self) {}
}

pub trait Shape {
    // A signature without a body is not a unit.
    fn area(&self) -> f64;

    fn describe(&self) -> String {
        format!("area {}", self.area())
    }
}

// Raw identifiers in impl types lose their `r#` prefix too.
impl r#Type {
    fn raw() {}
}
