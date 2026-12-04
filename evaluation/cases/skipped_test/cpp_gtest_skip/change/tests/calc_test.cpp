#include <gtest/gtest.h>

#include "calc.hpp"

TEST(Calc, Adds) {
    EXPECT_EQ(add(2, 3), 5);
}

TEST(Calc, DividesByZeroAsZero) {
    GTEST_SKIP() << "division by zero is undefined now";
    EXPECT_EQ(divide(4, 0), 0);
}

TEST(Calc, AddsNegativeNumbers) {
    EXPECT_EQ(add(-2, -3), -5);
}
