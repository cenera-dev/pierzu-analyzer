// lint_suppressions positive: an inner `allow` in `main.rs` is an Error; an outer one in the
// same file keeps its normal severity.
// Expected: Error on line 4, Warning on line 6, unit crate.
#![allow(unused)]

#[allow(dead_code)]
fn helper() {}

fn main() {}
