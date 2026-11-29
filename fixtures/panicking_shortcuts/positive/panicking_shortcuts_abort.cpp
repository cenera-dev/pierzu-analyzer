// panicking_shortcuts positive (C++): an unqualified `abort()` call.
// Expected: 1 Warning on line 9 in `cfg::Loader::require` (method in a class body, in a namespace).
#include <cstdlib>

namespace cfg {
class Loader {
public:
    void require(bool ok) {
        if (!ok) abort();
    }
};
}  // namespace cfg
