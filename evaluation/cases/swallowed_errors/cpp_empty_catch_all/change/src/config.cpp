#include <fstream>
#include <string>

std::string read_file(const std::string& path) {
    std::ifstream file(path);
    return std::string(std::istreambuf_iterator<char>(file), {});
}

int read_port(const std::string& path) {
    int port = 8080;
    try {
        port = std::stoi(read_file(path));
    } catch (...) {
    }
    return port;
}
