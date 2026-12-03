// fake_implementations positive (C++): the class of the members that
// `fake_implementations_member_defined_outside.cpp` defines outside it. No member is virtual and the class has no
// base class.
// Expected: no finding in this file.
#pragma once

namespace arcade::engine {

struct Game {};

class Runner {
public:
    bool run() const;
    bool run(const Game& game) const;
    static int score(int level);
    bool pause(int seconds);

    class Inner {
    public:
        int depth(int level);
    };
};

}  // namespace arcade::engine
