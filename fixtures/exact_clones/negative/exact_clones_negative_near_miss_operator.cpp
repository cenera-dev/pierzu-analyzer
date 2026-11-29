// exact_clones negative (C++, near-miss): the bodies differ in one operator (`+=` vs `-=` on line 26).
// Expected: no findings.
#include <cstddef>

long apply_credits(long* balances, const long* amounts, std::size_t n, long cap) {
    long applied = 0;
    for (std::size_t i = 0; i < n; ++i) {
        if (amounts[i] <= 0 || amounts[i] > cap) {
            continue;
        }
        balances[i] += amounts[i];
        applied += 1;
    }
    if (applied > cap) {
        applied = cap;
    }
    return applied * 2;
}

long apply_debits(long* balances, const long* amounts, std::size_t n, long cap) {
    long applied = 0;
    for (std::size_t i = 0; i < n; ++i) {
        if (amounts[i] <= 0 || amounts[i] > cap) {
            continue;
        }
        balances[i] -= amounts[i];
        applied += 1;
    }
    if (applied > cap) {
        applied = cap;
    }
    return applied * 2;
}
