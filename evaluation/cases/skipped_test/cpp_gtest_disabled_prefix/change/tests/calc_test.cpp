#include <gtest/gtest.h>

#include "calc.hpp"

TEST(Calc, Adds) {
    EXPECT_EQ(add(2, 3), 5);
}

TEST(Calc, DISABLED_DividesByZeroAsZero) {
    EXPECT_EQ(divide(4, 0), 0);
}

TEST(Calc, AddsNegativeNumbers) {
    EXPECT_EQ(add(-2, -3), -5);
}
