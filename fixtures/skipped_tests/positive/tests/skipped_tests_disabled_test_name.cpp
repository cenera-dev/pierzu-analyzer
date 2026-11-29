// skipped_tests positive: Google Test names starting with `DISABLED_` are Warnings.
// Expected: Warning on line 3 and Warning on line 7.
TEST(Parser, DISABLED_HandlesEmptyInput) {
    EXPECT_TRUE(true);
}

TEST_F(ParserFixture, DISABLED_HandlesUnicode) {
    EXPECT_TRUE(true);
}
