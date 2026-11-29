// exact_clones negative (C++, candidate minimum): identical bodies with 8 LOC but fewer than 50 tokens.
// Expected: no findings.

int first_positive(const int* xs, int n) {
    for (int i = 0; i < n; ++i) {
        if (xs[i] > 0) {
            return i;
        }
    }
    return n;
}

int first_positive_again(const int* xs, int n) {
    for (int i = 0; i < n; ++i) {
        if (xs[i] > 0) {
            return i;
        }
    }
    return n;
}
