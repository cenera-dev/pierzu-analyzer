// panicking_shortcuts negative (C++): the bodies of the sueve test macros `SUEVE_TEST` and `SUEVE_TEST_F` are test
// code, as those of Google Test.
// Expected: no findings.
#include <cstdlib>

#define SUEVE_TEST(suite, name) void suite##_##name()
#define SUEVE_TEST_F(fixture, name) void fixture##_##name()

SUEVE_TEST(Shutdown, ExitsCleanly) {
    std::exit(0);
}

SUEVE_TEST_F(ServerTest, AbortsOnCorruption) {
    abort();
}
