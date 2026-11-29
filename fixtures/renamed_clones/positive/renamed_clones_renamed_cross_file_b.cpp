// renamed_clones positive (C++): renamed clone of `renamed_clones_renamed_cross_file_a.cpp`, as an out-of-class
// method definition.
// Expected: group of 2 across files -> one Warning here (value 2), at line 12, unit `rpc::Client::reconnect`.
#include <stdexcept>
bool dial(unsigned n);

namespace rpc {
class Client {
public:
    unsigned long reconnect(unsigned tries, unsigned long start);
};
unsigned long Client::reconnect(unsigned tries, unsigned long start) {
    unsigned long wait = start;
    for (unsigned n = 0; n < tries; ++n) {
        if (dial(n)) {
            return wait;
        }
        wait = wait * 3 > 60000 ? 60000 : wait * 3;
        if (wait == 0) {
            throw std::logic_error("no wait");
        }
    }
    throw std::logic_error("unreachable host");
}
}  // namespace rpc
