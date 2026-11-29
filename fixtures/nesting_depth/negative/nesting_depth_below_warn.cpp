// nesting_depth expected: no finding. sum_pos = 3 (one below warn 4).
#include <vector>

int sum_pos(const std::vector<std::vector<int>>& rows) {
    int s = 0;
    for (const auto& row : rows) { // body depth 1
        for (int v : row) { // body depth 2
            if (v > 0) { // body depth 3
                s += v;
            }
        }
    }
    return s;
}
