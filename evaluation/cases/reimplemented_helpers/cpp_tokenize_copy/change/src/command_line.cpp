#include <string>
#include <vector>

std::vector<std::string> tokenize(const std::string& line, char delimiter) {
    std::vector<std::string> tokens;
    std::string token;
    for (char ch : line) {
        if (ch == delimiter) {
            if (!token.empty()) tokens.push_back(token);
            token.clear();
        } else {
            token += ch;
        }
    }
    tokens.push_back(token);
    return tokens;
}
