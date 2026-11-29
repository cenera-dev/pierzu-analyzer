// lint_suppressions negative: the attribute path must be exactly `allow` or `expect`;
// `my_tool::allow` is a different attribute. Expected: no finding.
#[my_tool::allow(anything)]
fn f() {}
