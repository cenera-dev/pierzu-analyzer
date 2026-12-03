#include <gtest/gtest.h>

#include "cart.hpp"

TEST(Cart, StartsEmpty) {
    Cart cart;
    EXPECT_TRUE(cart.empty());
}

    TEST(Cart, CopiesCompile) {
        Cart cart;
        Cart copy = cart;
        (void)copy;
        SUCCEED();
    }
