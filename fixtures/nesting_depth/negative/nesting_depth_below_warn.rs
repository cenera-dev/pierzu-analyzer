// nesting_depth expected: no finding. sum_pos = 3 (one below warn 4).
fn sum_pos(rows: &[Vec<i32>]) -> i32 {
    let mut s = 0;
    for row in rows { // body depth 1
        for v in row { // body depth 2
            if *v > 0 { // body depth 3
                s += v;
            }
        }
    }
    s
}
