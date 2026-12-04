#include <stdexcept>
#include <string>

bool is_read_only(const std::string& path) {
    return path.rfind("/sys/", 0) == 0;
}

void require_writable(const std::string& path) {
    if (is_read_only(path)) {
        throw std::runtime_error("operation not permitted on " + path);
    }
}
