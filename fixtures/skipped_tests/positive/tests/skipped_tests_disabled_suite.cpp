// skipped_tests positive: a Google Test suite whose name starts with `DISABLED_` skips every test in it.
// Expected: Warning on lines 3, 7, 11, 15, 19 and 23 (a test with both names disabled is one skipped test).
TEST(DISABLED_Parser, HandlesEmptyInput) {
    EXPECT_TRUE(true);
}

TEST_F(DISABLED_ParserFixture, HandlesUnicode) {
    EXPECT_TRUE(true);
}

TEST(DISABLED_Both, DISABLED_Twice) {
    EXPECT_TRUE(true);
}

TEST_P(DISABLED_Values, Runs) {
    EXPECT_TRUE(true);
}

TYPED_TEST(DISABLED_Typed, Runs) {
    EXPECT_TRUE(true);
}

TYPED_TEST_P(/* parked */ DISABLED_TypedP, Runs) {
    EXPECT_TRUE(true);
}
