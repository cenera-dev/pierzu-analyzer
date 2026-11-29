// cognitive_complexity expected: no finding. load = 14 (below warn 15).
// +0: break, continue, return, throw (C++ has no labeled break). (nN) = nesting level.
#include <stdexcept>
#include <string>
#include <vector>

std::vector<long> load(const std::vector<std::string>& lines) {
    std::vector<long> out;
    for (const std::string& line : lines) { // +1 for (n0)
        if (line.empty()) { // +2 if (n1)
            continue;
        }
        long n = std::stol(line);
        if (n < 0) throw std::invalid_argument(line); // +2 if (n1)
        while (out.size() > 10) { // +2 while (n1)
            if (out.size() > 20) { // +3 if (n2)
                return out;
            }
            break;
        }
        out.push_back(n);
    }
    do { // +1 do (n0)
        if (out.empty() && lines.empty()) { // +2 if (n1), +1 &&
            break;
        }
        out.pop_back();
    } while (!out.empty());
    return out;
}
