// cyclomatic_complexity edge: a match with a single arm adds +0.
// summarize = 10 -> Warning. (Counting the only arm would wrongly give 11.)
fn summarize(v: Option<i32>, a: bool, b: bool, c: bool) -> i32 {
    let n = match v {
        _ => 0, // single arm: +0
    };
    if a && b && c { // +1 if, +2 &&
        return 1;
    }
    if a || b || c { // +1 if, +2 ||
        return 2;
    }
    while n > 0 && a { // +1 while, +1 &&
        return 3;
    }
    for _ in 0..n {} // +1 for
    n
}
