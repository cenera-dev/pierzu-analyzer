// IN-01 positive (C++): a `throw` whose argument contains the string literal "not implemented".
// Expected: 1 Error on line 9 in `csv::export_rows`.
#include <stdexcept>
#include <string>
#include <vector>

namespace csv {
std::string export_rows(const std::vector<std::string>& rows) {
    throw std::logic_error("not implemented");
}
}  // namespace csv
