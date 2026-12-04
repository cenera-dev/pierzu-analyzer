// exact_clones negative: the const and the non-const overload of one function have the same body. Their
// declarations differ only in `const`, so the group is not reported. Expected: no finding.
#include <cstddef>
#include <stdexcept>
#include <vector>

namespace store {
class Shelf {
public:
    const int& item(std::size_t index) const {
        if (items_.empty()) {
            throw std::out_of_range("the shelf is empty");
        }
        if (index >= items_.size()) {
            throw std::out_of_range("the index is past the end");
        }
        if (index > limit_) {
            throw std::length_error("the index is over the limit");
        }
        return items_[index];
    }

    int& item(std::size_t index) {
        if (items_.empty()) {
            throw std::out_of_range("the shelf is empty");
        }
        if (index >= items_.size()) {
            throw std::out_of_range("the index is past the end");
        }
        if (index > limit_) {
            throw std::length_error("the index is over the limit");
        }
        return items_[index];
    }

private:
    std::vector<int> items_;
    std::size_t limit_ = 100;
};

int* first_positive(std::vector<int>& values) {
    for (std::size_t i = 0; i < values.size(); ++i) {
        if (values[i] > 0) {
            return &values[i];
        }
        if (values[i] < -1000) {
            break;
        }
    }
    return nullptr;
}

const int* first_positive(const std::vector<int>& values) {
    for (std::size_t i = 0; i < values.size(); ++i) {
        if (values[i] > 0) {
            return &values[i];
        }
        if (values[i] < -1000) {
            break;
        }
    }
    return nullptr;
}
}  // namespace store
