#pragma once

#include <string>
#include <vector>

inline std::vector<std::string> parse_csv_line(const std::string& line) {
    std::vector<std::string> fields(1);
    for (char c : line) {
        if (c == ',') {
            fields.emplace_back();
        } else {
            fields.back() += c;
        }
    }
    return fields;
}
