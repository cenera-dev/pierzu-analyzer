#include <cstdio>
#include <string>

std::string temp_name(int index) {
    return "tmp_" + std::to_string(index) + ".dat";
}

void remove_temp_files(int count) {
    for (int index = 0; index < count; ++index) {
        (void)std::remove(temp_name(index).c_str());
    }
}
