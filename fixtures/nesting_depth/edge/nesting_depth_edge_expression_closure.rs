// nesting_depth edge: a closure whose body is a bare expression (no `{ }`) still adds a level.
// scale = 4 -> Warning. Finding line = the line of the deepest construct (the closure).
fn scale(rows: &[Vec<i32>], k: i32) -> Vec<Vec<i32>> {
    let mut out = Vec::new();
    for row in rows { // body depth 1
        if !row.is_empty() { // body depth 2
            while out.len() < rows.len() { // body depth 3
                out.push(row.iter().map(|x| x * k).collect()); // closure body depth 4 <- deepest
                break;
            }
        }
    }
    out
}
