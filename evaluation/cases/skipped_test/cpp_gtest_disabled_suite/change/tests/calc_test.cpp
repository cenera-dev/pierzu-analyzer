#include <gtest/gtest.h>

#include "calc.hpp"

TEST(DISABLED_Calc, Adds) {
    EXPECT_EQ(add(2, 3), 5);
}

TEST(DISABLED_Calc, DividesByZeroAsZero) {
    EXPECT_EQ(divide(4, 0), 0);
}

TEST(DISABLED_Calc, AddsNegativeNumbers) {
    EXPECT_EQ(add(-2, -3), -5);
}
