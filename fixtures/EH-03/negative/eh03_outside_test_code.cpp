// EH-03 negative: EH-03 runs on test code only. In this normal file nothing counts:
// a commented-out test, a `DISABLED_` helper, `GTEST_SKIP()` in a helper.
// Expected: no finding.
// TEST(Parser, Old) {

void DISABLED_helper() {}

void maybe_skip() {
    GTEST_SKIP();
}
