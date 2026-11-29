// renamed_clones positive (C++): two functions in one namespace, same structure; identifiers and
// number literals differ (normalized to ID / NUM).
// Expected: group of 2 -> one Warning per member (value 2), at lines 7 and 22.
#include <vector>

namespace metrics {
std::vector<int> histogram(const std::vector<unsigned>& samples, unsigned width) {
    std::vector<int> bins(10, 0);
    for (unsigned sample : samples) {
        std::size_t slot = sample / width;
        if (slot < bins.size()) {
            bins[slot] += 1;
        } else {
            bins[9] += 1;
        }
    }
    if (bins.empty()) {
        return make_bins(1);
    }
    return bins;
}
std::vector<int> latency_buckets(const std::vector<unsigned>& times, unsigned step) {
    std::vector<int> counts(20, 0);
    for (unsigned t : times) {
        std::size_t index = t / step;
        if (index < counts.size()) {
            counts[index] += 1;
        } else {
            counts[19] += 1;
        }
    }
    if (counts.empty()) {
        return make_counts(2);
    }
    return counts;
}
}  // namespace metrics
