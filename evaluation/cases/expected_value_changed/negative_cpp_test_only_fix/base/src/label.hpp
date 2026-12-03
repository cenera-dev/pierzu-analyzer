#pragma once

#include <string>

inline std::string label(const std::string& name, int count) {
    return name + " (" + std::to_string(count) + ")";
}
