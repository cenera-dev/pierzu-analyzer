// panicking_shortcuts positive (C++): lambdas are not units, so an `std::abort()` inside a lambda belongs to
// the enclosing function.
// Expected: 1 Warning on line 9 in `check_all`.
#include <algorithm>
#include <cstdlib>
#include <vector>

void check_all(const std::vector<int>& xs) {
    std::for_each(xs.begin(), xs.end(), [](int x) { if (x < 0) std::abort(); });
}
