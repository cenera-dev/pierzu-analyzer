#include <string>

std::string strip_value(const std::string& value) {
    const char* spaces = " \t\r\n\"";
    const auto first = value.find_first_not_of(spaces);
    if (first == std::string::npos) {
        return {};
    }
    const auto last = value.find_last_not_of(spaces);
    return value.substr(first, last - first + 1);
}
