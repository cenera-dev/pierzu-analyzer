// fake_implementations edge (C++): members defined outside their class that are not reported (the reading that
// reports less): a member of a class with a base class, an overload of a member that has a `virtual` overload, a
// member declared `virtual`, a member of a class that two files declare, and a function of a namespace (no class has
// its scope).
// Expected: no findings.
#include "fake_implementations_edge_member_declarations.hpp"

namespace arcade::ui {

int Button::height(int scale) const { return 0; }

int Label::size(int width, int lines) const { return 0; }

int Label::lines(int count) const { return 1; }

int Clock::tick(int step) { return 0; }

}  // namespace arcade::ui

int arcade::tools::width(int text) { return 0; }
