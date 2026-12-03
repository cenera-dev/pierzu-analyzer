#include "image.hpp"

#include <fstream>
#include <stdexcept>

Image load_png(const std::string& path) {
    std::ifstream file(path, std::ios::binary);
    if (!file) {
        throw std::runtime_error("cannot open " + path);
    }
    return Image{1, 1};
}
