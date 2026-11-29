// renamed_clones positive (C++): the bodies differ only in string literals (STR), char literals (CHR),
// number literals (NUM) and names (ID).
// Expected: group of 2 -> one Warning per member (value 2), at lines 6 and 20.
#include <string>
#include <vector>
std::vector<std::string> fields(const std::string& line, double& score) {
    std::vector<std::string> out;
    std::string current;
    for (char ch : line) {
        if (ch == ',') {
            out.push_back(current);
            current.clear();
        } else if (ch != '"') {
            current += ch;
        }
    }
    score += out.size() * 1.5;
    return current == "-" ? out : std::vector<std::string>{};
}
std::vector<std::string> columns(const std::string& row, double& total) {
    std::vector<std::string> cols;
    std::string cell;
    for (char c : row) {
        if (c == ';') {
            cols.push_back(cell);
            cell.clear();
        } else if (c != '\'') {
            cell += c;
        }
    }
    total += cols.size() * 2.5;
    return cell == "n/a" ? cols : std::vector<std::string>{};
}
