#include <gtest/gtest.h>

#include "calc.hpp"

TEST(Calc, Adds) {
    EXPECT_EQ(add(2, 3), 5);
}

TEST(Calc, DividesByZeroAsZero) {
    EXPECT_EQ(divide(4, 0), 0);
}

TEST(Calc, AddsNegativeNumbers) {
    EXPECT_EQ(add(-2, -3), -5);
}

TEST(Calc, DisabledRoundingKeepsFraction) {
    EXPECT_EQ(divide(7, 2), 3);
}
