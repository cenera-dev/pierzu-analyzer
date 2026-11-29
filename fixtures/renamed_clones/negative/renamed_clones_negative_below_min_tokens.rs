// renamed_clones negative (candidate minimum): renamed bodies with 9 LOC but fewer than 50 tokens.
// Expected: no findings.

pub fn count_zeros(xs: &[u8]) -> usize {
    let mut n = 0;
    for x in xs {
        if *x == 0 {
            n += 1;
        }
    }
    n
}

pub fn count_blanks(cells: &[u8]) -> usize {
    let mut total = 0;
    for c in cells {
        if *c == 32 {
            total += 1;
        }
    }
    total
}
