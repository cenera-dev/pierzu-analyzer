#include <gtest/gtest.h>

#include "cart.hpp"

TEST(Cart, StartsEmpty) {
    Cart cart;
    EXPECT_TRUE(cart.empty());
}

    static void check_total(const Cart& cart, int expected) {
        EXPECT_EQ(cart.total(), expected);
    }

    TEST(Cart, TotalOfThreeItems) {
        Cart cart;
        cart.add(Item{1, 1});
        cart.add(Item{2, 2});
        cart.add(Item{3, 3});
        check_total(cart, 14);
    }
