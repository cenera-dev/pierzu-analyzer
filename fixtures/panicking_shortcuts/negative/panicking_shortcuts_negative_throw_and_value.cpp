// panicking_shortcuts negative (C++): `throw` is normal C++ error handling, and `.value()` cannot be told apart
// from other `value()` methods without types. Neither is reported.
// Expected: no findings.
#include <optional>
#include <stdexcept>

int port_or_throw(std::optional<int> port) {
    if (!port.has_value()) {
        throw std::invalid_argument("port missing");
    }
    return port.value();
}
