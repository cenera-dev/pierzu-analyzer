// exact_clones positive: two overloads of one name with the same body. Their declarations differ in more than
// `const` (the parameter type), so they are real copies and both are reported.
// Expected: Warning on the bodies of both lookup overloads, group size 2.
#include <stdexcept>
#include <string>
#include <vector>

namespace catalog {
class Index {
public:
    const std::string& lookup(int key) const {
        if (names_.empty()) {
            throw std::out_of_range("the index has no names");
        }
        if (key < 0 || key >= static_cast<int>(names_.size())) {
            throw std::out_of_range("the key is not in the index");
        }
        return names_.at(key);
    }

    const std::string& lookup(long key) const {
        if (names_.empty()) {
            throw std::out_of_range("the index has no names");
        }
        if (key < 0 || key >= static_cast<int>(names_.size())) {
            throw std::out_of_range("the key is not in the index");
        }
        return names_.at(key);
    }

private:
    std::vector<std::string> names_;
};
}  // namespace catalog
