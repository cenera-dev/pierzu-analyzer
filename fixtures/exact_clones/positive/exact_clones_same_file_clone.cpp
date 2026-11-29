// exact_clones positive (C++): two functions in one namespace with identical bodies.
// Expected: group of 2 -> one Warning per member (value 2), at lines 6 and 22.
#include <vector>

namespace stats {
int summarize(const std::vector<int>& values, int& largest) {
    int total = 0;
    int count = 0;
    largest = -2147483647;
    for (int v : values) {
        if (v > largest) {
            largest = v;
        }
        total += v;
        count += 1;
    }
    if (count == 0) {
        return 0;
    }
    return total / count;
}
int summarize_again(const std::vector<int>& values, int& largest) {
    int total = 0;
    int count = 0;
    largest = -2147483647;
    for (int v : values) {
        if (v > largest) {
            largest = v;
        }
        total += v;
        count += 1;
    }
    if (count == 0) {
        return 0;
    }
    return total / count;
}
}  // namespace stats
