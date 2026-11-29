// exact_clones negative (near-miss): the bodies differ in one operator (`+=` vs `-=` on line 25).
// Expected: no findings.

pub fn apply_credits(balances: &mut [i64], amounts: &[i64], cap: i64) -> i64 {
    let mut applied = 0;
    for (balance, amount) in balances.iter_mut().zip(amounts) {
        if *amount <= 0 || *amount > cap {
            continue;
        }
        *balance += *amount;
        applied += 1;
    }
    if applied > cap {
        applied = cap;
    }
    applied * 2
}

pub fn apply_debits(balances: &mut [i64], amounts: &[i64], cap: i64) -> i64 {
    let mut applied = 0;
    for (balance, amount) in balances.iter_mut().zip(amounts) {
        if *amount <= 0 || *amount > cap {
            continue;
        }
        *balance -= *amount;
        applied += 1;
    }
    if applied > cap {
        applied = cap;
    }
    applied * 2
}
