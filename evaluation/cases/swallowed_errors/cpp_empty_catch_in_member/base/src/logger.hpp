#pragma once

#include <fstream>
#include <string>

class Logger {
public:
    explicit Logger(const std::string& path) : file_(path) {}

private:
    std::ofstream file_;
};
