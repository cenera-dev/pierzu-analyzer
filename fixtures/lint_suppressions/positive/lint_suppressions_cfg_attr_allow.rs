// lint_suppressions positive: `allow` inside `cfg_attr(..., allow(...))` counts.
// Expected: Warning on line 3.
#[cfg_attr(feature = "fast", allow(dead_code))]
fn maybe_unused() {}
