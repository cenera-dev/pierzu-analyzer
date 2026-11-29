// swallowed_errors positive (C++): `catch (X&) {}` with an empty body swallows that exception type.
// Expected: 1 Warning on line 11 (the catch clause) in `Parser::parse_or_zero` (method in a class body).
#include <stdexcept>

class Parser {
public:
    int parse(const char* text);
    int parse_or_zero(const char* text) {
        try {
            return parse(text);
        } catch (const std::invalid_argument&) {
        }
        return 0;
    }
};
