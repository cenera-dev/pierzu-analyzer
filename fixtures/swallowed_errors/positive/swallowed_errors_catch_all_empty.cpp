// swallowed_errors positive (C++): `catch (...) {}` swallows every exception.
// Expected: 1 Warning on line 10 (the catch clause) in `store::save`.
#include <string>
void write_file(const std::string& path);

namespace store {
void save(const std::string& path) {
    try {
        write_file(path);
    } catch (...) {}
}
}  // namespace store
