// cyclomatic_complexity edge: `&&` in an `if let` chain counts: +1 for the if, +1 for each &&.
// pick = 10 -> Warning.
fn pick(x: Option<i32>, y: Option<i32>, z: bool) -> i32 {
    if let Some(a) = x && a > 0 { // +1 if, +1 &&
        return a;
    }
    if let Some(b) = y && let Some(a) = x && b > a { // +1 if, +2 &&
        return b;
    }
    if z || x.is_none() { // +1 if, +1 ||
        return 0;
    }
    for _ in 0..3 {} // +1 for
    match y {
        Some(v) => v, // first arm: +0
        None => -1,   // +1
    }
}
