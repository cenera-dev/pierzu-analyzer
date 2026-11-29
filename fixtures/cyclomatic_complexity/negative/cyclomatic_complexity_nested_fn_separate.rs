// cyclomatic_complexity expected: no finding. outer = 6, inner = 6.
// A nested fn is its own unit and its content does NOT count toward the parent
// (adding them together would give 12, wrongly above warn 10).
fn outer(a: i32, b: i32) -> i32 {
    fn inner(x: i32) -> i32 {
        if x > 0 && x < 10 { // +1 if, +1 &&
            return 1;
        }
        if x == 20 || x == 30 { // +1 if, +1 ||
            return 2;
        }
        for _ in 0..x {} // +1 for
        x
    }
    if a > b && b > 0 { // +1 if, +1 &&
        return inner(a);
    }
    while a < 0 || b < 0 { // +1 while, +1 ||
        return 0;
    }
    for _ in 0..b {} // +1 for
    a + b
}
