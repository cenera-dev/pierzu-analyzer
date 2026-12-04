#pragma once

#include <string>

struct Image {
    int width = 0;
    int height = 0;
};

Image load_png(const std::string& path);
Image load_jpeg(const std::string& path);
