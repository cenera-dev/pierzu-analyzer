#pragma once

#include <vector>

struct Item {
    int price = 0;
    int quantity = 0;
};

class Cart {
public:
    void add(Item item) { items_.push_back(item); }
    int total() const {
        int sum = 0;
        for (const Item& item : items_) {
            sum += item.price * item.quantity;
        }
        return sum;
    }
    bool empty() const { return items_.empty(); }

private:
    std::vector<Item> items_;
};
