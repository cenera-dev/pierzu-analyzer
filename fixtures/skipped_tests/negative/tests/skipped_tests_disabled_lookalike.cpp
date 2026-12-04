// skipped_tests negative: test and suite names that do not start with `DISABLED_`. Expected: no finding.
TEST(Parser, NotDISABLED_Yet) {
    EXPECT_TRUE(true);
}

TEST(Parser, Disabled_LowerCase) {
    EXPECT_TRUE(true);
}

TEST(NotDISABLED_Parser, Runs) {
    EXPECT_TRUE(true);
}

TEST_F(Disabled_Fixture, Runs) {
    EXPECT_TRUE(true);
}
