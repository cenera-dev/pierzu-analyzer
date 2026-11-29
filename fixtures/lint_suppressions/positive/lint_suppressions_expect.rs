// lint_suppressions positive: `expect(...)` counts like `allow(...)`.
// Expected: Warning on line 3 (unused_mut) and Info on line 9 (non_camel_case_types).
#[expect(unused_mut)]
fn f() -> u8 {
    let mut x = 1;
    x
}

#[expect(non_camel_case_types)]
struct snake_struct;
