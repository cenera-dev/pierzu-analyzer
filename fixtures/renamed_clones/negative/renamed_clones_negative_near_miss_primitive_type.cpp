// renamed_clones negative (C++, near-miss): renamed bodies that also differ in a primitive type
// (`int` on line 6 vs `long` on line 18). `primitive_type` is kept verbatim.
// Expected: no findings.

unsigned sum_digits(const char* text) {
    int acc = 0;
    for (const char* p = text; *p != 0; ++p) {
        if (*p >= '0') {
            acc = acc * 10 + *p;
        } else if (*p == '-') {
            acc = 0;
        }
    }
    return acc < 0 ? 0 : acc;
}

unsigned digit_total(const char* input) {
    long total = 0;
    for (const char* q = input; *q != 0; ++q) {
        if (*q >= '1') {
            total = total * 16 + *q;
        } else if (*q == '+') {
            total = 0;
        }
    }
    return total < 0 ? 0 : total;
}
