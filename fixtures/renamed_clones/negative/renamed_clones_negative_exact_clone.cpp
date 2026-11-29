// renamed_clones negative (C++): the two bodies are exact clones. exact_clones reports this group, so renamed_clones
// MUST NOT report it again.
// Expected: no renamed_clones findings.
#include <vector>

std::vector<int> merge_sorted(const std::vector<int>& left, const std::vector<int>& right) {
    std::vector<int> out;
    std::size_t i = 0, j = 0;
    while (i < left.size() && j < right.size()) {
        if (left[i] <= right[j]) {
            out.push_back(left[i]);
            ++i;
        } else {
            out.push_back(right[j]);
            ++j;
        }
    }
    out.insert(out.end(), left.begin() + i, left.end());
    return out;
}

std::vector<int> merge_sorted_copy(const std::vector<int>& left, const std::vector<int>& right) {
    std::vector<int> out;
    std::size_t i = 0, j = 0;
    while (i < left.size() && j < right.size()) {
        if (left[i] <= right[j]) {
            out.push_back(left[i]);
            ++i;
        } else {
            out.push_back(right[j]);
            ++j;
        }
    }
    out.insert(out.end(), left.begin() + i, left.end());
    return out;
}
