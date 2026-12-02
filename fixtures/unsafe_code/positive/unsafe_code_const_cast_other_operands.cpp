// unsafe_code positive: a `const_cast` stays a Warning when its operand is not a call on
// `static_cast<const X&>(*this)` or `std::as_const(*this)`.
// Expected: Warning on lines 12, 13 and 14, unit store::Shelf::edit.
#include <cstddef>
#include <vector>

namespace store {
class Shelf {
public:
    const int& item(std::size_t index) const { return items_.at(index); }
    void edit(const Shelf& other, std::size_t index) {
        const_cast<int&>(static_cast<const Shelf&>(other).item(index)) = 0;
        const_cast<int&>(static_cast<const Shelf*>(this)->item(index)) = 1;
        const_cast<int&>(items_.at(index)) = 2;
    }

private:
    std::vector<int> items_;
};
}  // namespace store
