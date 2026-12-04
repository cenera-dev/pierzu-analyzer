#include <string>

bool is_read_only(const std::string& path) {
    return path.rfind("/sys/", 0) == 0;
}
