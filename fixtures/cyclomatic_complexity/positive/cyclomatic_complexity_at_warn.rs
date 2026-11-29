// cyclomatic_complexity expected: classify = 10 -> Warning (boundary: exactly at warn 10).
// Counted: 1 base + the increments marked on each line.
fn classify(n: i32, flag: bool) -> &'static str {
    if n < 0 && flag {
        // +1 if, +1 &&
        "neg"
    } else if n == 0 || !flag {
        // +1 if (else if is its own if_expression), +1 ||
        "zero"
    } else if n < 10 {
        // +1 if
        "small"
    } else {
        // plain else: +0
        for i in 0..n {
            // +1 for
            while i > 5 {
                // +1 while
                break;
            }
        }
        match n {
            10 => "ten",    // first arm: +0
            11 => "eleven", // +1 arm
            _ => "big",     // +1 arm
        }
    }
}
