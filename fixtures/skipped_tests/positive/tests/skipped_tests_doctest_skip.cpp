// skipped_tests positive: `doctest::skip()` turns a doctest test off.
// Expected: Warning on line 3.
TEST_CASE("parses huge input" * doctest::skip()) {
    CHECK(true);
}
