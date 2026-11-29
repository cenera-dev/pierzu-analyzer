// skipped_tests positive: a Catch2 test with a `[.]` or `[!hide]` tag (any case) is hidden from a default run.
// Expected: Warnings on lines 3, 7 and 11.
TEST_CASE("parses huge input", "[.]") {
    REQUIRE(true);
}

TEST_CASE("talks to the network", "[!hide]") {
    REQUIRE(true);
}

TEST_CASE("old tag spelling", "[parser][!HIDE]") {
    REQUIRE(true);
}
