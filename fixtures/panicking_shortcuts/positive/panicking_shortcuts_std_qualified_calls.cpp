// panicking_shortcuts positive (C++): the `std::`-qualified forms.
// Expected in `fail`: 4 Warnings, lines 8 (std::abort), 10 (std::terminate),
// 12 (std::exit), 14 (std::quick_exit).
#include <cstdlib>
#include <exception>

void fail(int how) {
    if (how == 0) std::abort();
    if (how == 1) {
        std::terminate();
    }
    if (how == 2) std::exit(2);
    if (how == 3) {
        std::quick_exit(3);
    }
}
