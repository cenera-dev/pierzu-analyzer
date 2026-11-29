// skipped_tests positive: `GTEST_SKIP()` in a test is a Warning.
// Expected: Warning on line 4.
TEST(Network, Downloads) {
    GTEST_SKIP() << "needs network";
    EXPECT_TRUE(true);
}
