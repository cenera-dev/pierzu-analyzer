// cognitive_complexity expected: tokenize = 27 -> Error (above error 25).
// Deep nesting dominates: the innermost `if` alone adds +5. A parenthesized
// boolean group is its own sequence. (nN) = nesting level.
#include <string>
#include <vector>

std::vector<std::string> tokenize(const std::string& src, bool strict) {
    std::vector<std::string> out;
    std::string cur;
    for (char ch : src) { // +1 for (n0)
        if (ch == ' ') { // +2 if (n1)
            if (!cur.empty()) { // +3 if (n2)
                out.push_back(cur);
                cur.clear();
            }
        } else if (ch == '#' && strict) { // +1 else if, +1 &&
            break;
        } else { // +1 else
            cur += ch;
        }
        switch (ch) { // +2 switch (n1)
        case '(':
        case ')':
            if (strict || cur.size() > 1) { // +3 if (n2), +1 ||
                for (char c : cur) { // +4 for (n3)
                    if (c == '(') { // +5 if (n4)
                        out.emplace_back(1, c);
                    }
                }
            }
            break;
        }
    }
    if ((!cur.empty() && strict) || out.empty()) { // +1 if (n0), +1 (&& group), +1 (||)
        out.push_back(cur);
    }
    return out;
}
