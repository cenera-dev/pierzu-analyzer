#pragma once

#include <exception>
#include <string>

std::string download(const std::string& url);

inline std::string download_with_retries(const std::string& url, int attempts) {
    for (int attempt = 0; attempt < attempts; ++attempt) {
        try {
            return download(url);
        } catch (const std::exception&) {}
    }
    return {};
}
