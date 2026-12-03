#include <gtest/gtest.h>

#include "cart.hpp"

TEST(Cart, StartsEmpty) {
    Cart cart;
    EXPECT_TRUE(cart.empty());
}

    TEST(Cart, TotalOfTwoItems) {
        Cart cart;
        cart.add(Item{3, 2});
        cart.add(Item{5, 1});
        cart.total();
    }
