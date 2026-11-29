// cognitive_complexity expected: scan = 25 -> Error (boundary: exactly at error 25).
// Statements under a `case` are inside the switch body (+1 nesting); so is a lambda body.
#include <vector>

int scan(const std::vector<std::vector<int>>& grid, int target) {
    if (grid.empty()) return -1; // +1 if (n0)
    for (size_t r = 0; r < grid.size(); ++r) { // +1 for (n0)
        for (size_t c = 0; c < grid[r].size(); ++c) { // +2 for (n1)
            int v = grid[r][c];
            if (v == target) { // +3 if (n2)
                return static_cast<int>(r);
            } else if (v > target && c > 0) { // +1 else if, +1 &&
                continue;
            }
            switch (v - target) { // +3 switch (n2)
            case 1:
                while (v > 0) { // +4 while (n3)
                    --v;
                }
                break;
            default:
                break;
            }
        }
    }
    int i = 0;
    while (true) { // +1 while (n0)
        ++i;
        if (i > 10 || target < 0 || grid[0].empty()) { // +2 if (n1), +1 ||
            break;
        }
    }
    auto ok = [&](const std::vector<int>& row) {
        for (int v : row) { // +2 for (n1, in lambda)
            if (v > 0) return true; // +3 if (n2)
        }
        return false;
    };
    return static_cast<int>(ok(grid[0]));
}
