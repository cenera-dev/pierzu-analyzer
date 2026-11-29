// nesting_depth expected: find = 4 -> Warning (boundary: exactly at warn 4).
// The function body is depth 0; each comment gives the depth of that construct's body.
// Finding line = the line of the deepest construct (the `if`).
fn find(grid: &[Vec<i32>], target: i32) -> bool {
    for row in grid { // body depth 1
        for v in row { // body depth 2
            while *v > 0 { // body depth 3
                if *v == target { // body depth 4 <- deepest
                    return true;
                }
                break;
            }
        }
    }
    false
}
