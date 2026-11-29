// exact_clones positive (maximality): identical function bodies whose inner `for` blocks are
// also eligible clones. Only the outer bodies are reported.
// Expected: group of 2 -> Warnings at lines 5 and 21 (value 2); nothing for lines 7 and 24.

pub fn normalize_rows(grid: &mut [Vec<f64>], floor: f64) -> usize {
    let mut changed = 0;
    for row in grid.iter_mut() {
        let mut total = 0.0;
        for cell in row.iter() {
            total += cell.abs();
        }
        if total > floor && total.is_finite() {
            for cell in row.iter_mut() {
                *cell = (*cell / total).max(floor).min(1.0);
            }
            changed += 1;
        }
    }
    changed
}

pub fn normalize_columns(grid: &mut [Vec<f64>], floor: f64) -> usize {
    let mut changed = 0;
    for row in grid.iter_mut() {
        let mut total = 0.0;
        for cell in row.iter() {
            total += cell.abs();
        }
        if total > floor && total.is_finite() {
            for cell in row.iter_mut() {
                *cell = (*cell / total).max(floor).min(1.0);
            }
            changed += 1;
        }
    }
    changed
}
