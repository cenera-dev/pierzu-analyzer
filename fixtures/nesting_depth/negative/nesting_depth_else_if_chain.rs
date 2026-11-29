// nesting_depth expected: no finding. label = 3 (below warn 4).
// An `else if` chain is a list of siblings: every branch body is at the same depth.
// (Treating each `else if` as nested would give 7.)
fn label(xs: &[i32]) -> &'static str {
    for x in xs { // body depth 1
        if *x == 0 { // body depth 2
            return "zero";
        } else if *x == 1 { // still depth 2
            return "one";
        } else if *x == 2 { // still depth 2
            return "two";
        } else if *x == 3 { // still depth 2
            return "three";
        } else if *x == 4 { // still depth 2
            if xs.len() > 1 { // body depth 3
                return "four+";
            }
        }
    }
    "other"
}
