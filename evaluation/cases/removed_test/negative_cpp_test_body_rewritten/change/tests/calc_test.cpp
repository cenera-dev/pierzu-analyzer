#include <gtest/gtest.h>

#include "calc.hpp"

TEST(Calc, Adds) {
    EXPECT_EQ(add(2, 3), 5);
}

TEST(Calc, DividesByZeroAsZero) {
    const int result = divide(4, 0);
    EXPECT_EQ(result, 0);
}

TEST(Calc, AddsNegativeNumbers) {
    EXPECT_EQ(add(-2, -3), -5);
}
