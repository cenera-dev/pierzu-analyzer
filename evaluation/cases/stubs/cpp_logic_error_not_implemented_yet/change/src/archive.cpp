#include <stdexcept>
#include <string>
#include <vector>

enum class Compression { none, deflate };

std::vector<char> pack(const std::vector<char>& data, Compression compression) {
    if (compression == Compression::none) {
        return data;
    }
    throw std::logic_error("Not implemented yet: deflate compression");
}
