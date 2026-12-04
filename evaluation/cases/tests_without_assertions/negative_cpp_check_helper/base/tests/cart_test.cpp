#include <gtest/gtest.h>

#include "cart.hpp"

TEST(Cart, StartsEmpty) {
    Cart cart;
    EXPECT_TRUE(cart.empty());
}
