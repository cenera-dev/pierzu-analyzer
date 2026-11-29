// lint_suppressions edge: `unused` and every `unused_*` lint are Warnings; a lint that merely
// starts with "un" is not. Expected: Warning lines 3 and 6, Info line 9.
#[allow(unused)]
fn a() {}

#[allow(unused_imports)]
mod b {}

#[allow(unreachable_code)]
fn c() {}
