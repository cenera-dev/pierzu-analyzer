// lint_suppressions positive: `clippy::*` lints are Warnings, including lint groups.
// Expected: Warning on line 3 and Warning on line 6.
#[allow(clippy::too_many_arguments)]
fn wide(a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8, h: u8) {}

#[allow(clippy::all)]
fn everything() {}
