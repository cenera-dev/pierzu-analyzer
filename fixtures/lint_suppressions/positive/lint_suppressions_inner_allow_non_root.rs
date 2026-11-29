// lint_suppressions positive: an inner attribute in a file that is not a crate root keeps the
// normal severity. Expected: Warning on line 3 (clippy), Info on line 4.
#![allow(clippy::pedantic)]
#![allow(missing_docs)]

pub fn api() {}
