// lint_suppressions positive: an inner `allow` at a crate root (`src/lib.rs`) is an Error, whatever
// the lint. Expected: Error on line 3 and Error on line 4, unit crate.
#![allow(dead_code)]
#![allow(missing_docs)]

pub fn api() {}
