// lint_suppressions positive: suppressions also count inside a Google Test body.
// Expected: Warning on line 4.
TEST(Lints, CountInTests) {
    long x = 0;  // NOLINT(google-runtime-int)
    EXPECT_EQ(x, 0);
}
