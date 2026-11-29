// cyclomatic_complexity expected: shapes::Grid::count = 13 -> Warning (above warn 10, below error 20).
// Counted: 1 base + 12. A method defined inside a class body is a unit.
#include <vector>

namespace shapes {
class Grid {
public:
    int count(const std::vector<int>& cells, bool wrap) const {
        int n = 0;
        for (int c : cells) { // +1 for_range_loop
            if (c > 0 && c < 9) { // +1 if, +1 &&
                ++n;
            } else if (c == -1 || wrap) { // +1 if, +1 ||
                --n;
            }
            switch (c) {
            case 1: // +1
            case 2: // +1 (a fall-through case still has a value)
                n += 2;
                break;
            case 3: // +1
                n += 3;
                break;
            default: // +0
                break;
            }
        }
        while (n > 100 and (wrap or n > 1000)) { // +1 while, +1 and, +1 or
            n /= 2;
        }
        return n < 0 ? 0 : n; // +1 ?:
    }
};
}  // namespace shapes
