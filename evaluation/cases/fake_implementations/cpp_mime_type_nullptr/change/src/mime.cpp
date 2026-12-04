#include <string>

bool has_extension(const std::string& path) {
    return path.find('.') != std::string::npos;
}

const char* mime_type(const std::string& path) {
    return nullptr;
}
