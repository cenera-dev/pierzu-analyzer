// tests_without_assertions positive: Google Test and sueve tests that check nothing.
// Expected: Info on lines 12, 17, 21 and 25 (the test macros).
#define TEST(suite, name) void suite##_##name()
#define TEST_F(fixture, name) void fixture##_##name()
#define SUEVE_TEST(suite, name) void suite##_##name()
#define SUEVE_TEST_F(fixture, name) void fixture##_##name()

int add(int a, int b) {
    return a + b;
}

TEST(Math, Adds) {
    int sum = add(1, 2);
    sum += 1;
}

TEST_F(MathFixture, AddsZero) {
    add(1, 0);
}

SUEVE_TEST(Math, AddsTwice) {
    add(add(1, 2), 3);
}

SUEVE_TEST_F(MathFixture,
             AddsNegatives) {
    add(-1, -2);
}
