#include <gtest/gtest.h>

#include <iostream>

#include "cart.hpp"

TEST(Cart, StartsEmpty) {
    Cart cart;
    EXPECT_TRUE(cart.empty());
}

TEST(Cart, PrintsTotal) {
    Cart cart;
    cart.add(Item{7, 7});
    std::cout << "total: " << cart.total() << '\n';
}
