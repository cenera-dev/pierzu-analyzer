#include <gtest/gtest.h>

#include "cart.hpp"

TEST(Cart, StartsEmpty) {
    Cart cart;
    EXPECT_TRUE(cart.empty());
}

    TEST(Cart, TotalOfOneItem) {
        Cart cart;
        cart.add(Item{4, 3});
        // EXPECT_EQ(cart.total(), 12);
    }
