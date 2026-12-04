#include <string>

std::string temp_name(int index) {
    return "tmp_" + std::to_string(index) + ".dat";
}
