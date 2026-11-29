// lint_suppressions positive: one finding per lint listed in one attribute.
// Expected: two Warnings on line 3 (dead_code, unused_variables).
#[allow(dead_code, unused_variables)]
fn unused() {
    let x = 1;
}
