// skipped_tests negative: comments that do not match the commented-out-test pattern.
// Expected: no finding.
// TYPED_TEST(Suite, Name) {
// TEST_SUITE(Parser) {
// TESTING(x)
// see TEST(Parser, Works) below
/* TEST(Parser, Old) { */
// SUEVE_TEST(Parser, Older) {

TEST(Parser, Works) {
    EXPECT_TRUE(true);
}
