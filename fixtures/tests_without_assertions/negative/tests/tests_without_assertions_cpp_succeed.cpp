// tests_without_assertions negative: `SUCCEED()`, `GTEST_SUCCEED()` and `SUEVE_SUCCEED()` say on purpose that the
// test passes when it runs to its end, so they count as assertions.
// Expected: no finding.
#define TEST(suite, name) void suite##_##name()
#define SUEVE_TEST(suite, name) void suite##_##name()
#define SUCCEED() ((void)0)
#define GTEST_SUCCEED() ((void)0)
#define SUEVE_SUCCEED() ((void)0)

int add(int a, int b) {
    return a + b;
}

TEST(Math, Succeeds) {
    add(1, 2);
    SUCCEED();
}

TEST(Math, OnlySucceeds) {
    SUCCEED();
}

TEST(Math, SucceedsWithTheLongName) {
    add(1, 2);
    GTEST_SUCCEED();
}

SUEVE_TEST(Names, Linked) {
    SUEVE_SUCCEED();
}
