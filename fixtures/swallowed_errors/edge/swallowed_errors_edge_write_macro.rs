// swallowed_errors edge: `let _ = write!(...)` / `let _ = writeln!(...)` are macro invocations
// (opaque), not calls, so they are not reported by default.
// Expected: no findings.
use std::fmt::Write;

pub fn render(out: &mut String, name: &str) {
    let _ = write!(out, "Hello, ");
    let _ = writeln!(out, "{name}!");
}
