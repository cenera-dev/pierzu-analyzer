// unsafe_code positive: a `const_cast` stays a Warning unless a non-const member function calls the member of the
// same name on `static_cast<const X&>(*this)` or `std::as_const(*this)` and removes `const` from the result.
// Expected: Warning on lines 20, 21 and 22 (unit store::Shelf::edit), 24 (store::Shelf::front), 25
// (store::Shelf::item#2), 26 (store::Shelf::at#2), 27 (store::Shelf::operator[]#2) and 30 (a lambda in
// store::Shelf::first).
// Needs C++17 (`std::as_const`).
#include <cstddef>
#include <utility>
#include <vector>

namespace store {
class Shelf {
public:
    const int& item(std::size_t index) const { return items_.at(index); }
    const int& at(std::size_t index) const { return items_.at(index); }
    const int& operator[](std::size_t index) const { return items_[index]; }

    void edit(const Shelf& other, std::size_t index) {
        // The receiver is not `*this`, or not a `const` reference.
        const_cast<int&>(static_cast<const Shelf&>(other).item(index)) = 0;
        const_cast<int&>(static_cast<const Shelf*>(this)->item(index)) = 1;
        const_cast<int&>(items_.at(index)) = 2;
    }
    int& front() { return const_cast<int&>(std::as_const(*this).item(0)); }
    int& item(std::size_t index, bool) const { return const_cast<int&>(std::as_const(*this).item(index)); }
    int& at(std::size_t index) { return const_cast<int&>(static_cast<const Shelf&>(*this)[index]); }
    int& operator[](std::size_t index) { return const_cast<int&>(std::as_const(*this).at(index)); }
    int& first() {
        // In a lambda, `*this` can be a copy the lambda holds.
        auto read = [*this]() -> int& { return const_cast<int&>(std::as_const(*this).first()); };
        return read();
    }
    const int& first() const { return items_.front(); }

private:
    std::vector<int> items_;
};
}  // namespace store
