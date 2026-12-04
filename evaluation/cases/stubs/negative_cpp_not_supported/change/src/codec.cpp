#include <stdexcept>
#include <string>

std::string extension_of(const std::string& name) {
    auto dot = name.rfind('.');
    return dot == std::string::npos ? std::string{} : name.substr(dot + 1);
}

int codec_for(const std::string& name) {
    const std::string extension = extension_of(name);
    if (extension == "wav") {
        return 1;
    }
    if (extension == "flac") {
        return 2;
    }
    throw std::invalid_argument("format not supported: " + extension);
}
