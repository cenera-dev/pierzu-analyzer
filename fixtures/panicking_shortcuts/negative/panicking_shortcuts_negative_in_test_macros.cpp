// panicking_shortcuts negative (C++): calls inside test-macro bodies are test code and excluded
// (Google Test `TEST`, `TEST_F`; Boost.Test `BOOST_AUTO_TEST_CASE`).
// Expected: no findings.
#include <cstdlib>

TEST(Shutdown, ExitsCleanly) {
    std::exit(0);
}

TEST_F(ServerTest, AbortsOnCorruption) {
    abort();
}

BOOST_AUTO_TEST_CASE(terminates) {
    std::terminate();
}
