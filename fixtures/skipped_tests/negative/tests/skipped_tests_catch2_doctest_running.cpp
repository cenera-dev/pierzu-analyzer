// skipped_tests negative: Catch2 / doctest tests that run: a non-hiding tag, no tag, no `doctest::skip()`.
// Expected: no finding.
TEST_CASE("parses small input", "[fast]") {
    REQUIRE(true);
}

TEST_CASE("parses empty input") {
    CHECK(true);
}

SCENARIO("parser reads a file", "[parser][io]") {
    REQUIRE(true);
}
