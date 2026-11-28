// EH-01 negative: casts to `void` are not reported by EH-01 (see ER-01).
// Expected: no finding.
int compute();

void discard(int x) {
    (void)x;
    (void)compute();
    static_cast<void>(x);
}
