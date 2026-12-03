#include <cstdint>
#include <string>
#include <vector>

std::string bytes_to_hex(const std::vector<std::uint8_t>& data) {
    static const char hex_digits[] = "0123456789ABCDEF";
    std::string result;
    result.reserve(data.size() * 2 + 2);
    result += "0x";
    for (std::uint8_t value : data) {
        result += hex_digits[value >> 4];
        result += hex_digits[value & 0x0F];
    }
    return result;
}
