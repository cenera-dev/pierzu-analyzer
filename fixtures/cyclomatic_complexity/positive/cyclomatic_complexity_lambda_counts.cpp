// cyclomatic_complexity expected: keep_valid = 10 -> Warning.
// Lambdas are not units: their decision points count toward the enclosing function.
#include <algorithm>
#include <vector>

std::vector<int> keep_valid(std::vector<int> xs, bool strict) {
    auto bad = [strict](int x) {
        if (strict && x > 0) { // +1 if, +1 &&
            return x % 2 == 0 || x > 100; // +1 ||
        } else if (x == 0) { // +1 if
            return false;
        }
        return x > -10 && x < 10; // +1 &&
    };
    xs.erase(std::remove_if(xs.begin(), xs.end(), bad), xs.end());
    std::for_each(xs.begin(), xs.end(), [](int& x) { x = x > 5 ? 5 : x; }); // +1 ?:
    for (int& x : xs) { // +1 for_range_loop
        while (x > 3 || x < -3) x /= 2; // +1 while, +1 ||
    }
    return xs;
}
