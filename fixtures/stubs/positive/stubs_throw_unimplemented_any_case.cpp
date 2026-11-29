// stubs positive (C++): the message match is case-insensitive and may be part of a longer string.
// Expected in `Codec`: 1 Error on line 10 in `Codec::encode`, 1 Error on line 13 in `Codec::decode`.
#include <stdexcept>
#include <vector>

class Codec {
public:
    std::vector<unsigned char> encode(const std::vector<unsigned char>& in) {
        if (in.empty()) return {};
        throw std::runtime_error("Codec::encode: Unimplemented for non-empty input");
    }
    std::vector<unsigned char> decode(const std::vector<unsigned char>& in) {
        throw std::runtime_error("NOT IMPLEMENTED");
    }
};
