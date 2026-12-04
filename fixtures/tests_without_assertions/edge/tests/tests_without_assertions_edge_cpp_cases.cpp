// tests_without_assertions edge cases in C++.
// - A macro defined in the same file whose text holds an assertion counts as a helper: not reported.
// - An assertion in a member function of a local class does not count for the test around it: reported.
// - `expected_total` does not start with the word `expect`: reported.
// - `scope.exit()` is a method, not the `exit` that ends the program: reported.
// Expected: Info on lines 19, 30 and 38.
#define TEST(suite, name) void suite##_##name()
#define EXPECT_EQ(a, b) ((void)((a) == (b)))
#define VERIFY_SUM(a, b, sum) EXPECT_EQ(add(a, b), sum)

int add(int a, int b) {
    return a + b;
}

TEST(Math, VerifiesWithAMacro) {
    VERIFY_SUM(1, 2, 3);
}

TEST(Math, HasALocalClassThatExpects) {
    struct Checker {
        void check() {
            EXPECT_EQ(add(1, 2), 3);
        }
    };
    add(1, 2);
}

int expected_total();

TEST(Math, ComputesTheExpectedTotal) {
    expected_total();
}

struct Scope {
    void exit() {}
};

TEST(Math, LeavesAScope) {
    Scope scope;
    scope.exit();
}
