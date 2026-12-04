#include <vector>

int total(const std::vector<int>& items, int discount) {
    int sum = 0;
    for (int item : items) {
        if (item > 100) {
            sum += item / 2;
        } else {
            sum += item * 2;
        }
    }
    if (sum > discount) {
        sum -= discount;
    }
    int floor = discount / 4;
    if (sum < floor) {
        sum = floor;
    }
    return sum + sum / 10;
}

int total_minus_tax(const std::vector<int>& items, int discount) {
    int sum = 0;
    for (int item : items) {
        if (item > 100) {
            sum += item / 2;
        } else {
            sum += item * 2;
        }
    }
    if (sum > discount) {
        sum -= discount;
    }
    int floor = discount / 4;
    if (sum < floor) {
        sum = floor;
    }
    return sum - sum / 10;
}
