// fake_implementations positive (C++): members defined outside their class, whose class is found in another file of
// the project with a plain (not virtual) declaration and no base class.
// Expected: Info on lines 10, 12, 14 and 18.
#include "fake_implementations_member_declared_in_header.hpp"

namespace arcade::engine {

bool Runner::run() const { return false; }

bool Runner::run(const Game& game) const { return true; }

int Runner::score(int level) { return 0; }

int Runner::Inner::depth(int level) { return 0; }

}  // namespace arcade::engine

bool arcade::engine::Runner::pause(int seconds) {
    return false;
}
