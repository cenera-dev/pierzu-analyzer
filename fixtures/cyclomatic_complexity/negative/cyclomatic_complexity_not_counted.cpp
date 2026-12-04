// cyclomatic_complexity expected: no finding. drain = 9 (below warn 10).
// Not counted: else, default, return, break, continue, goto, throw, the lambda itself.
#include <stdexcept>
#include <vector>

int drain(std::vector<int>& items, int limit) {
    int sum = 0;
    auto twice = [](int v) { return v * 2; };
retry:
    while (!items.empty()) { // +1 while
        int x = items.back();
        items.pop_back();
        if (x < 0) { // +1 if
            continue;
        } else {
            sum += twice(x);
        }
        switch (x) { // +1 switch
        case 7:
            goto retry;
        default:
            break;
        }
        if (sum > limit || x == 13) { // +1 if, +1 ||
            throw std::runtime_error("limit");
        }
    }
    for (int i = 0; i < 3 && sum > 0; ++i) { // +1 for, +1 &&
        sum -= i;
    }
    return sum > 0 ? sum : 0; // +1 ?:
}
