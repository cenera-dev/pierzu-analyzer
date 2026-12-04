#include <gtest/gtest.h>

#include "cart.hpp"

TEST(Cart, StartsEmpty) {
    Cart cart;
    EXPECT_TRUE(cart.empty());
}

    TEST(Cart, NotEmptyAfterAdd) {
        Cart cart;
        cart.add(Item{1, 1});
        ASSERT_FALSE(cart.empty());
    }
