// exact_clones negative (C++, candidate minimum): identical bodies with more than 50 tokens but
// only 5 LOC each (the minimum is LOC >= 6 AND >= 50 tokens).
// Expected: no findings.

int clamp_all(int* xs, int len, int lo, int hi) {
    int n = 0; for (int i = 0; i < len; ++i) { if (xs[i] < lo) { xs[i] = lo; ++n; } else if (xs[i] > hi) { xs[i] = hi; ++n; } }
    if (n > len) { n = len; } if (lo > hi) { return 0; }
    return n * 2 + len;
}

int clamp_each(int* xs, int len, int lo, int hi) {
    int n = 0; for (int i = 0; i < len; ++i) { if (xs[i] < lo) { xs[i] = lo; ++n; } else if (xs[i] > hi) { xs[i] = hi; ++n; } }
    if (n > len) { n = len; } if (lo > hi) { return 0; }
    return n * 2 + len;
}
