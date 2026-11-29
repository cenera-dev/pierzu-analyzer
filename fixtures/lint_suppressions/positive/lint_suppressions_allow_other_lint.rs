// lint_suppressions positive: a lint that is neither clippy nor dead_code/unused* is Info.
// Expected: Info on line 3.
#[allow(non_snake_case)]
fn MixedCase() {}
