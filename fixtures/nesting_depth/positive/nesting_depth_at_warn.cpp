// nesting_depth expected: find = 4 -> Warning (boundary: exactly at warn 4).
// The function body is depth 0; each comment gives the depth of that construct's body.
// Finding line = the line of the deepest construct (the `if`).
#include <vector>

bool find(const std::vector<std::vector<int>>& grid, int target) {
    for (const auto& row : grid) { // body depth 1
        for (size_t i = 0; i < row.size(); ++i) { // body depth 2
            while (row[i] > 0) { // body depth 3
                if (row[i] == target) { // body depth 4 <- deepest
                    return true;
                }
                break;
            }
        }
    }
    return false;
}
