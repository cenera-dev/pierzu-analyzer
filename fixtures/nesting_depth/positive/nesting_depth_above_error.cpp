// nesting_depth expected: deep = 7 -> Error (above error 6).
// Finding line = the line of the deepest construct (the innermost `if`).
#include <vector>

int deep(const std::vector<std::vector<std::vector<int>>>& a) {
    int s = 0;
    for (const auto& x : a) { // body depth 1
        for (const auto& y : x) { // body depth 2
            for (int z : y) { // body depth 3
                if (z > 0) { // body depth 4
                    while (s < z) { // body depth 5
                        do { // body depth 6
                            if (s % 2 == 0) { // body depth 7 <- deepest
                                ++s;
                            }
                        } while (false);
                        ++s;
                    }
                }
            }
        }
    }
    return s;
}
