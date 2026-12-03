#include <stdexcept>
#include <string>
#include <vector>

std::vector<std::string> split(const std::string& text, char separator) {
    std::vector<std::string> parts;
    std::string part;
    for (char c : text) {
        if (c == separator) {
            parts.push_back(part);
            part.clear();
        } else {
            part += c;
        }
    }
    parts.push_back(part);
    return parts;
}

std::vector<double> parse_numbers(const std::string& text) {
    std::vector<double> numbers;
    for (const std::string& part : split(text, ',')) {
        try {
            numbers.push_back(std::stod(part));
        } catch (const std::exception&) { }
    }
    return numbers;
}
