// nesting_depth edge: a match arm whose value is an `if` with no braces around it.
// The arm body is one level below the match; the `if` body is one more.
// pick = 4 -> Warning. Finding line = the line of the deepest construct (the inner `if`).
fn pick(xs: &[Option<i32>]) -> i32 {
    let mut best = 0;
    for x in xs { // body depth 1
        match x { // arm bodies depth 2
            Some(v) => if *v > best { // body depth 3
                if *v % 2 == 0 { best = *v } // body depth 4 <- deepest
            },
            None => {}
        }
    }
    best
}
