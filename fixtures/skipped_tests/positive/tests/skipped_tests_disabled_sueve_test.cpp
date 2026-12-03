// skipped_tests positive: sueve tests are read as Google Tests, so a `DISABLED_` name is a Warning.
// Expected: Warning on line 7 and Warning on line 11.
#define SUEVE_TEST(suite, name) void suite##_##name()
#define SUEVE_TEST_F(fixture, name) void fixture##_##name()
#define SUEVE_EXPECT_TRUE(condition) ((void)(condition))

SUEVE_TEST(Parser, DISABLED_HandlesEmptyInput) {
    SUEVE_EXPECT_TRUE(true);
}

SUEVE_TEST_F(DISABLED_ParserFixture, HandlesUnicode) {
    SUEVE_EXPECT_TRUE(true);
}

SUEVE_TEST(Parser, HandlesSpaces) {
    SUEVE_EXPECT_TRUE(true);
}
