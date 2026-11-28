// IN-01 negative (C++): throws whose message is not a stub message, a rethrow, and an exception
// type named like a stub but without a matching string literal.
// Expected: no findings.
#include <stdexcept>

struct NotImplementedError {};

int read_block(int fd) {
    if (fd < 0) {
        throw std::invalid_argument("negative file descriptor");
    }
    try {
        throw std::runtime_error("disk full: implemented quota reached");
    } catch (...) {
        throw;
    }
    throw NotImplementedError{};
}
