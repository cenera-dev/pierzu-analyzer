// exact_clones negative (C++): identical bodies inside Google Test `TEST(...)` macros are test code,
// so they are not candidates.
// Expected: no findings.
#include <vector>

TEST(Fixture, BuildsSmall) {
    std::vector<unsigned long> out;
    unsigned long seed = 17;
    for (unsigned long i = 0; i < 64; ++i) {
        seed = seed * 31 + i;
        if (seed % 3 == 0) {
            out.push_back(seed / 3);
        }
    }
    EXPECT_FALSE(out.empty());
}

TEST(Fixture, BuildsSmallAgain) {
    std::vector<unsigned long> out;
    unsigned long seed = 17;
    for (unsigned long i = 0; i < 64; ++i) {
        seed = seed * 31 + i;
        if (seed % 3 == 0) {
            out.push_back(seed / 3);
        }
    }
    EXPECT_FALSE(out.empty());
}
