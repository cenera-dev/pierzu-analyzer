// exact_clones negative (candidate minimum): identical bodies with 9 LOC but fewer than 50 tokens.
// Expected: no findings.

pub fn first_even(xs: &[u8]) -> u8 {
    for x in xs {
        if x % 2 == 0 {
            return *x;
        }
    }
    let none = 0;
    none
}

pub fn first_even_again(xs: &[u8]) -> u8 {
    for x in xs {
        if x % 2 == 0 {
            return *x;
        }
    }
    let none = 0;
    none
}
