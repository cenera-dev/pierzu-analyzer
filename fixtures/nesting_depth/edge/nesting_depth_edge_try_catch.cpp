// nesting_depth edge (C++): the try body and the catch body each add one level.
// load = 4 -> Warning. Finding line = the line of the deepest construct (the `if` in the catch).
#include <stdexcept>
#include <string>
#include <vector>

int load(const std::vector<std::string>& xs) {
    int sum = 0;
    for (const auto& x : xs) { // body depth 1
        try { // body depth 2
            sum += std::stoi(x);
        } catch (const std::invalid_argument&) { // body depth 2
            while (sum > 0) { // body depth 3
                if (sum % 2 == 0) { // body depth 4 <- deepest
                    --sum;
                }
                --sum;
            }
        }
    }
    return sum;
}
