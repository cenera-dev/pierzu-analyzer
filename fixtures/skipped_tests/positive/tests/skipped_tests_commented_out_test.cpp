// skipped_tests positive: comments that look like a commented-out test macro are Warnings.
// Expected: Warnings on lines 3, 6, 7, 8 and 9.
// TEST(Parser, Old) {
//     EXPECT_TRUE(true);
// }
//TEST_F(ParserFixture, Older) {
  // TEST_P(ParamSuite, Oldest) {
// TEST_CASE("legacy case") {
// BOOST_AUTO_TEST_CASE (boost_case) {

TEST(Parser, StillRuns) {
    EXPECT_TRUE(true);
}
