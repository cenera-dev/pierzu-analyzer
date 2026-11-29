// panicking_shortcuts positive (C++): the unqualified forms `terminate`, `exit`, `quick_exit`, `_Exit`.
// Expected in `app::stop`: 4 Warnings, lines 10, 11, 12, 13.
#include <cstdlib>
#include <exception>
using std::terminate;

namespace app {
void stop(int code) {
    switch (code) {
        case 0: terminate();
        case 1: exit(1);
        case 2: quick_exit(2);
        default: _Exit(code);
    }
}
}  // namespace app
