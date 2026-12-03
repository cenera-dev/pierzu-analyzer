// tests_without_assertions negative: skipped tests (that is `skipped_tests`), empty tests (that is `stubs`) and a
// test helper are not reported.
// Expected: no finding.
#define TEST(suite, name) void suite##_##name()
#define GTEST_SKIP() return
#define CONCAT_NAMES(a, b) a##b
#define UNIQUE_NAME(a, b) CONCAT_NAMES(a, b)
#define TEST_CASE(...) static void UNIQUE_NAME(test_case_, __LINE__)()

int add(int a, int b) {
    return a + b;
}

void helper_without_assertion() {
    add(1, 2);
}

TEST(Math, DISABLED_Adds) {
    add(1, 2);
}

TEST(DISABLED_Math, AddsZero) {
    add(1, 0);
}

TEST(Math, SkipsItself) {
    GTEST_SKIP();
    add(1, 2);
}

TEST_CASE("hidden", "[.]") {
    add(1, 2);
}

TEST_CASE("skipped" * doctest::skip()) {
    add(1, 2);
}

TEST(Math, Empty) {}

TEST(Math, OnlyAComment) {
    // Written later.
}

#define SKIP(reason) return
#define SUEVE_SKIP(reason) return

TEST(Math, SkipsWithSueveOrCatch2) {
    SKIP("slow");
    add(1, 2);
}

TEST(Math, SkipsWithTheSueveName) {
    SUEVE_SKIP("slow");
    add(1, 2);
}
