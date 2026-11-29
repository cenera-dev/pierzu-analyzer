// cognitive_complexity edge (C++): `try` adds nothing and does not nest; each `catch` is +1 + nesting
// and nests its own body. parse_all = 15 -> Warning. (nN) = nesting level.
#include <stdexcept>
#include <string>
#include <vector>

int parse_all(const std::vector<std::string>& xs) {
    int sum = 0;
    try {
        for (const auto& x : xs) { // +1 for (n0: the try body is not nested)
            if (x.empty()) { // +2 if (n1)
                continue;
            }
            sum += std::stoi(x);
        }
    } catch (const std::invalid_argument&) { // +1 catch (n0)
        if (sum > 0) { // +2 if (n1, inside the catch body)
            return sum;
        }
    } catch (const std::out_of_range&) { // +1 catch (n0)
        for (int i = 0; i < 3; ++i) { // +2 for (n1)
            if (i == sum || sum < 0) { // +3 if (n2), +1 ||
                return -1;
            }
        }
    } catch (...) { // +1 catch (n0)
        return -2;
    }
    return sum > 0 ? sum : 0; // +1 ?: (n0)
}
