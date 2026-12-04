#pragma once

#include <fstream>
#include <ios>
#include <string>

class Logger {
public:
    explicit Logger(const std::string& path) : file_(path) {
        file_.exceptions(std::ios::badbit);
    }

    void write(const std::string& line) {
        try {
            file_ << line << '\n';
        } catch (std::ios_base::failure&) {
        }
    }

private:
    std::ofstream file_;
};
