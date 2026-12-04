#pragma once

#include <string>
#include <vector>

struct Item {
    std::string name;
    int stock = 0;
};

class Inventory {
public:
    void add(Item item) { items_.push_back(std::move(item)); }

private:
    std::vector<Item> items_;
};
