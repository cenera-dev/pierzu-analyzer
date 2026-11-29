// lint_suppressions negative: attributes that are not `allow` / `expect`. Expected: no finding.
#[derive(Debug, Clone)]
struct S;

#[cfg_attr(feature = "serde", derive(Debug))]
struct T;

#[inline]
#[must_use]
fn f() -> u8 {
    1
}
