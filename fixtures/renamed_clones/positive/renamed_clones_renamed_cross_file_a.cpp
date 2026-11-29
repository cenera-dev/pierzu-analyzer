// renamed_clones positive (C++): renamed clone of `renamed_clones_renamed_cross_file_b.cpp` (names, numbers and
// string literals differ).
// Expected: group of 2 across files -> one Warning here (value 2), at line 8, unit `net::connect`.
#include <stdexcept>
bool try_open(unsigned attempt);

namespace net {
unsigned long connect(unsigned attempts, unsigned long base) {
    unsigned long delay = base;
    for (unsigned attempt = 0; attempt < attempts; ++attempt) {
        if (try_open(attempt)) {
            return delay;
        }
        delay = delay * 2 > 30000 ? 30000 : delay * 2;
        if (delay == 0) {
            throw std::runtime_error("zero delay");
        }
    }
    throw std::runtime_error("gave up");
}
}  // namespace net
