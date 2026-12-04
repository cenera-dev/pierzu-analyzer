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
            while i > 5 && flag {
                // +1 while, +1 &&
                break;
            }
        }
        match n {
            // +1 match (once, whatever the number of arms)
            10 => "ten",
            11 => "eleven",
            _ => "big",
        }
    }
}
