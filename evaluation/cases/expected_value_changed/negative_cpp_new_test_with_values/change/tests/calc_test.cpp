#include <gtest/gtest.h>

#include "calc.hpp"

TEST(Calc, Adds) {
    EXPECT_EQ(add(2, 3), 5);
    EXPECT_EQ(add(-2, 2), 0);
    EXPECT_EQ(add(0, 0), 0);
}

TEST(Calc, DividesByZeroAsZero) {
    EXPECT_EQ(divide(4, 0), 0);
    EXPECT_EQ(divide(0, 0), 0);
}

TEST(Calc, Squares) {
    EXPECT_EQ(square(3), 9);
    EXPECT_EQ(square(-4), 16);
}
