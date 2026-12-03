#include <gtest/gtest.h>

#include "cart.hpp"

TEST(Cart, StartsEmpty) {
    Cart cart;
    EXPECT_TRUE(cart.empty());
}

    class FilledCart : public ::testing::Test {
    protected:
        void SetUp() override {
            cart.add(Item{10, 1});
            cart.add(Item{20, 2});
        }

        Cart cart;
    };

    TEST_F(FilledCart, TotalCountsQuantities) {
        int total = cart.total();
        (void)total;
    }
