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

TEST(Calc, DividesEvenly) {
    EXPECT_EQ(divide(9, 3), 3);
}
