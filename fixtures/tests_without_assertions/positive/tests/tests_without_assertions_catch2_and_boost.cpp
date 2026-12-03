// tests_without_assertions positive: Catch2 and Boost.Test tests that check nothing. A `SECTION` is part of its
// test: the finding is at the test, not at the section.
// Expected: Info on lines 14 and 21.
#define CONCAT_NAMES(a, b) a##b
#define UNIQUE_NAME(a, b) CONCAT_NAMES(a, b)
#define TEST_CASE(...) static void UNIQUE_NAME(test_case_, __LINE__)()
#define SECTION(...) if (true)
#define BOOST_AUTO_TEST_CASE(name) void name()

int twice(int x) {
    return 2 * x;
}

TEST_CASE("doubles", "[math]") {
    int result = twice(2);
    SECTION("again") {
        result = twice(result);
    }
}

BOOST_AUTO_TEST_CASE(doubles_zero) {
    twice(0);
}
