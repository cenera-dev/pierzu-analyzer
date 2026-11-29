// renamed_clones negative (near-miss): renamed bodies that also differ in one operator
// (`<` on line 8 vs `>` on line 21). Operators are kept verbatim.
// Expected: no findings.

pub fn lowest_index(xs: &[i64], start: usize) -> Option<usize> {
    let mut best: Option<usize> = None;
    for i in start..xs.len() {
        if best.map_or(true, |b| xs[i] < xs[b]) {
            best = Some(i);
        }
        if xs[i] == i64::MIN {
            break;
        }
    }
    best
}

pub fn highest_index(ys: &[i64], from: usize) -> Option<usize> {
    let mut top: Option<usize> = None;
    for k in from..ys.len() {
        if top.map_or(true, |t| ys[k] > ys[t]) {
            top = Some(k);
        }
        if ys[k] == i64::MIN {
            break;
        }
    }
    top
}
