// lint_suppressions negative: `warn`, `deny` and `forbid` tighten lints; they do not suppress them.
// Expected: no finding.
#![deny(unsafe_code)]

#[warn(dead_code)]
fn a() {}

#[forbid(unused_variables)]
fn b() {}
