// nesting_depth edge (C++): a body without braces is still a body and adds a level.
// count = 4 -> Warning. Finding line = the line of the deepest construct (the `if`).
#include <vector>

int count(const std::vector<std::vector<int>>& rows) {
    int n = 0;
    for (const auto& row : rows) // body depth 1
        for (int v : row) // body depth 2
            while (v-- > 0) // body depth 3
                if (v % 2 == 0) // body depth 4 <- deepest
                    ++n;
    return n;
}
