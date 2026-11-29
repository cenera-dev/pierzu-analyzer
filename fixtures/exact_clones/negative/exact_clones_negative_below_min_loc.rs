// exact_clones negative (candidate minimum): identical bodies with more than 50 tokens but only
// 5 LOC each (the minimum is LOC >= 6 AND >= 50 tokens).
// Expected: no findings.

pub fn clamp_all(xs: &mut [i32], lo: i32, hi: i32) -> usize {
    let mut n = 0; for x in xs.iter_mut() { if *x < lo { *x = lo; n += 1; } else if *x > hi { *x = hi; n += 1; } }
    let total = xs.len(); if n > total { n = total; } if lo > hi { return 0; }
    n * 2 + total
}

pub fn clamp_each(xs: &mut [i32], lo: i32, hi: i32) -> usize {
    let mut n = 0; for x in xs.iter_mut() { if *x < lo { *x = lo; n += 1; } else if *x > hi { *x = hi; n += 1; } }
    let total = xs.len(); if n > total { n = total; } if lo > hi { return 0; }
    n * 2 + total
}
