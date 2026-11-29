// renamed_clones negative (C++, near-miss): renamed bodies that also differ in one operator
// (`<` on line 8 vs `>` on line 21). Operators are kept verbatim.
// Expected: no findings.

int lowest_index(const long* xs, int n, int start) {
    int best = -1;
    for (int i = start; i < n; ++i) {
        if (best < 0 || xs[i] < xs[best]) {
            best = i;
        }
        if (xs[i] == -9223372036854775807L) {
            break;
        }
    }
    return best;
}

int highest_index(const long* ys, int m, int from) {
    int top = -1;
    for (int k = from; k < m; ++k) {
        if (top < 0 || ys[k] > ys[top]) {
            top = k;
        }
        if (ys[k] == -9223372036854775807L) {
            break;
        }
    }
    return top;
}
