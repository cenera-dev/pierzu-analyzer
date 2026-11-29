// renamed_clones negative (C++, candidate minimum): renamed bodies with 9 LOC but fewer than 50 tokens.
// Expected: no findings.

int count_zeros(const unsigned char* xs, int n) {
    int total = 0;
    for (int i = 0; i < n; ++i) {
        if (xs[i] == 0) {
            ++total;
        }
    }
    return total;
}

int count_blanks(const unsigned char* cells, int m) {
    int found = 0;
    for (int k = 0; k < m; ++k) {
        if (cells[k] == 32) {
            ++found;
        }
    }
    return found;
}
