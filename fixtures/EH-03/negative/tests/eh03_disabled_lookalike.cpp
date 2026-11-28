// EH-03 negative: names that do not start with `DISABLED_`. Expected: no finding.
TEST(Parser, NotDISABLED_Yet) {
    EXPECT_TRUE(true);
}

TEST(Parser, Disabled_LowerCase) {
    EXPECT_TRUE(true);
}
