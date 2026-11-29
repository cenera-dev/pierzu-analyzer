// cognitive_complexity edge (C++): a lambda adds 0 itself, but its body is nested one level deeper.
// evens = 15 -> Warning. (nN) = nesting level.
#include <algorithm>
#include <vector>

int evens(const std::vector<std::vector<int>>& rows, int limit) {
    for (const auto& row : rows) { // +1 for (n0)
        std::for_each(row.begin(), row.end(), [limit](int v) {
            if (v < -limit) { // +3 if (n2: for body, then lambda body)
                v = 0;
            }
        });
    }
    auto keep = [limit](int v) {
        if (v > limit) { // +2 if (n1)
            return false;
        } else if (v % 2 == 0) { // +1 else if
            return true;
        } else { // +1 else
            return false;
        }
    };
    auto shrink = [](int x) {
        while (x > 100) { // +2 while (n1)
            if (x % 3 == 0) { // +3 if (n2)
                x /= 3;
            }
            --x;
        }
        return x;
    };
    int n = 0;
    for (const auto& row : rows) n += std::count_if(row.begin(), row.end(), keep); // +1 for (n0)
    return shrink(n) > 0 ? n : 0; // +1 ?: (n0)
}
