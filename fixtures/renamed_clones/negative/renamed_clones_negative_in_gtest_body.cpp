// renamed_clones negative (C++): renamed clones inside Google Test `TEST(...)` bodies are test code,
// so they are not candidates.
// Expected: no findings.
#include <vector>

TEST(Users, MakesSome) {
    std::vector<unsigned> users;
    unsigned id = 100;
    for (unsigned i = 0; i < 40; ++i) {
        id = id * 7 + i;
        if (id % 5 == 0) {
            users.push_back(id);
        }
    }
    EXPECT_FALSE(users.empty());
}

TEST(Groups, MakesSome) {
    std::vector<unsigned> groups;
    unsigned gid = 200;
    for (unsigned k = 0; k < 30; ++k) {
        gid = gid * 9 + k;
        if (gid % 4 == 0) {
            groups.push_back(gid);
        }
    }
    EXPECT_FALSE(groups.empty());
}
