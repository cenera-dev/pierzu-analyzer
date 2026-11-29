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
                *x % 2 == 0 || *x > 100 // +1 ||
            } else if *x == 0 { // +1 if
                false
            } else {
                *x > -10 && *x < 10 // +1 &&
            }
        })
        .map(|x| match x { 1 => 10, 2 => 20, _ => x }) // +2 arms after the first
        .take_while(|x| *x < 1000 || strict) // +1 ||
        .collect()
}
