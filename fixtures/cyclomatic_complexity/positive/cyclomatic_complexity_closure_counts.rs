// cyclomatic_complexity expected: keep_valid = 10 -> Warning.
// Closures are not units: their decision points count toward the enclosing fn.
// Counted: 1 base + 9, most of them inside closures.
fn keep_valid(xs: &[i32], strict: bool) -> Vec<i32> {
    if xs.is_empty() { // +1 if
        return Vec::new();
    }
    xs.iter()
        .copied()
        .filter(|x| {
            if strict && *x > 0 { // +1 if, +1 &&
                *x % 2 == 0 || *x > 100 // +0: not in a condition
            } else if *x == 0 || *x == 1 { // +1 if, +1 ||
                false
            } else {
                *x > -10 && *x < 10 // +0: not in a condition
            }
        })
        .map(|x| match x { 1 => 10, 2 => 20, _ => x }) // +1 match
        .map(|x| if x < 0 || x > 999 && strict { 0 } else { x }) // +1 if, +1 ||, +1 &&
        .collect()
}
