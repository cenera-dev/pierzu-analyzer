// lint_suppressions negative: an `allow` in a comment or a string is not an attribute.
// Expected: no finding.
// #[allow(dead_code)]
/* #![allow(unused)] */
fn f() -> &'static str {
    "#[allow(dead_code)]"
}
