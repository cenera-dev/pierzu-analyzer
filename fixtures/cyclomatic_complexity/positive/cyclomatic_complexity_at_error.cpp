// cyclomatic_complexity expected: geo::Parser::parse = 20 -> Error (boundary: exactly at error 20).
// Out-of-class definition: the scope `Parser::` joins the namespace path. throw adds nothing.
#include <stdexcept>
#include <string>

namespace geo {
class Parser {
public:
    int parse(const std::string& s);
};

int Parser::parse(const std::string& s) {
    int value = 0;
    try {
        for (char c : s) { // +1 for_range_loop
            switch (c) { // +1 switch
            case '0': case '1': case '2':
                value = value * 10 + (c - '0');
                break;
            case '-':
                value = -value;
                break;
            default:
                if (c == ' ' || c == '\t' || c == '\n') continue; // +1 if, +2 ||
                throw std::invalid_argument("bad");
            }
        }
    } catch (const std::invalid_argument&) { // +1 catch
        return -1;
    } catch (const std::out_of_range&) { // +1 catch
        return -2;
    } catch (...) { // +1 catch
        return -3;
    }
    if (value > 1000 && value < 5000 || value == 42) { // +1 if, +1 &&, +1 ||
        value = 0;
    } else if (value < 0) { // +1 if
        value = -value;
    }
    while (value > 99 && value != 500 || value < -99) value /= 10; // +1 while, +1 &&, +1 ||
    do { --value; } while (value > 50 && value % 7 != 0); // +1 do, +1 &&
    return value > 9 ? value : (value < 0 ? 0 : value); // +2 ?:
}
}  // namespace geo
