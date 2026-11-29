// renamed_clones edge (C++): a function and a renamed copy inside a Google Test `TEST(...)` body. The test
// body is test code, so only one candidate is left and there is no group.
// Expected: no findings.

unsigned checksum(const unsigned char* bytes, unsigned n) {
    unsigned a = 1;
    unsigned b = 0;
    for (unsigned i = 0; i < n; ++i) {
        a = (a + bytes[i]) % 65521;
        b = (b + a) % 65521;
    }
    if (a == 0 && b == 0) {
        return 1;
    }
    return (b << 16) | a;
}

TEST(Checksum, ReferenceSum) {
    unsigned lo = 1;
    unsigned hi = 0;
    for (unsigned k = 0; k < len; ++k) {
        lo = (lo + data[k]) % 65521;
        hi = (hi + lo) % 65521;
    }
    if (lo == 0 && hi == 0) {
        return 1;
    }
    return (hi << 16) | lo;
}
