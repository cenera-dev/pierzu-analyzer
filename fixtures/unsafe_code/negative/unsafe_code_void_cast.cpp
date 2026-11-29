// unsafe_code negative: casts to `void` are not reported by unsafe_code (see swallowed_errors).
// Expected: no finding.
int compute();

void discard(int x) {
    (void)x;
    (void)compute();
    static_cast<void>(x);
}
