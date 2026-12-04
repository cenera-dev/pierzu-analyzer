#include <string>

bool has_extension(const std::string& path) {
    return path.find('.') != std::string::npos;
}
