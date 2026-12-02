// unsafe_code negative: the non-const overload calls the const overload of the same name and removes `const` from
// the result. This is the standard way to share one body between a const and a non-const overload. The function
// `operator[]` uses `[]`. The definition can be outside the class. Expected: no finding.
// Needs C++17 (`std::as_const`).
#include <cstddef>
#include <utility>
#include <vector>

namespace store {
using std::as_const;

class Shelf {
public:
    const int& item(std::size_t index) const { return items_.at(index); }
    int& item(std::size_t index) { return const_cast<int&>(static_cast<const Shelf&>(*this).item(index)); }

    const int& first() const { return items_.front(); }
    int& first() { return const_cast<int&>(std::as_const(*this).first()); }

    const int& last() const { return items_.back(); }
    int& last() { return const_cast<int&>(as_const(*this).last()); }

    const int& middle() const { return items_.at(items_.size() / 2); }
    int& middle() { return const_cast<int&>(/* the const overload */ ::std::as_const(*this).middle()); }

    const int& operator[](std::size_t index) const { return items_[index]; }
    int& operator[](std::size_t index) { return const_cast<int&>(static_cast<Shelf const&>(*this)[index]); }

    const int& top() const { return items_.back(); }
    int& top();

private:
    std::vector<int> items_;
};

int& Shelf::top() { return const_cast<int&>(std::as_const(*this).top()); }
}  // namespace store
