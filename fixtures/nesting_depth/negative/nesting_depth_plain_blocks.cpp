// nesting_depth expected: no finding. total = 3 (below warn 4).
// Plain `{ }` compound statements do not add depth (counting the five plain blocks would give 8).
#include <vector>

int total(const std::vector<int>& v) {
    int s = 0;
    {
        {
            for (int x : v) { // body depth 1
                {
                    if (x > 0) { // body depth 2
                        {
                            while (s < x) { // body depth 3
                                {
                                    ++s;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    return s;
}
