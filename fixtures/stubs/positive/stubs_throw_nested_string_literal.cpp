// stubs positive (C++): the string literal is nested inside the thrown expression; the rule says
// the argument "contains" a matching literal.
// Expected: 1 Error on line 10 in `plugin::Loader::load`.
#include <stdexcept>
#include <string>

namespace plugin {
struct Loader {
    void load(const std::string& name) {
        throw std::logic_error(name + std::string(": not implemented yet"));
    }
};
}  // namespace plugin
