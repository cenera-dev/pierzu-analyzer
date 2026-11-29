// renamed_clones negative (near-miss): renamed bodies that also call different macros
// (`assert!` on line 8 vs `debug_assert!` on line 22). Macro names are kept verbatim.
// Expected: no findings.

pub fn window_sum(values: &[i32], size: usize) -> Vec<i32> {
    let mut sums = Vec::new();
    let mut acc = 0;
    assert!(size > 0);
    for (i, v) in values.iter().enumerate() {
        acc += *v;
        if i >= size {
            acc -= values[i - size];
            sums.push(acc);
        }
    }
    sums
}

pub fn block_sum(items: &[i32], span: usize) -> Vec<i32> {
    let mut totals = Vec::new();
    let mut run = 0;
    debug_assert!(span > 0);
    for (k, x) in items.iter().enumerate() {
        run += *x;
        if k >= span {
            run -= items[k - span];
            totals.push(run);
        }
    }
    totals
}
