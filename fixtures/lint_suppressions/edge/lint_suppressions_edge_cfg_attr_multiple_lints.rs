// lint_suppressions edge: one finding per lint inside a `cfg_attr`.
// Expected: two Warnings on line 3 (dead_code, clippy::needless_return).
#[cfg_attr(not(test), allow(dead_code, clippy::needless_return))]
fn f() -> u8 {
    return 1;
}
