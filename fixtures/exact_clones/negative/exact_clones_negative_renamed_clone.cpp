// exact_clones negative (C++): same structure, but local names differ. That is a renamed clone
// (renamed_clones), not an exact clone.
// Expected: no findings.
#include <array>
#include <vector>

std::array<int, 3> classify(const std::vector<unsigned>& scores) {
    std::array<int, 3> buckets{0, 0, 0};
    for (unsigned s : scores) {
        int index = s < 50 ? 0 : (s < 80 ? 1 : 2);
        buckets[index] += 1;
    }
    int total = buckets[0] + buckets[1] + buckets[2];
    if (total == 0 || buckets[2] > total) {
        return {0, 0, 0};
    }
    return buckets;
}

std::array<int, 3> grade(const std::vector<unsigned>& marks) {
    std::array<int, 3> bins{0, 0, 0};
    for (unsigned m : marks) {
        int slot = m < 50 ? 0 : (m < 80 ? 1 : 2);
        bins[slot] += 1;
    }
    int all = bins[0] + bins[1] + bins[2];
    if (all == 0 || bins[2] > all) {
        return {0, 0, 0};
    }
    return bins;
}
