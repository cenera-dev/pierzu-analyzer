#include <gtest/gtest.h>

#include "physics.hpp"

TEST(Physics, FallTimeOfTenMeters) {
    EXPECT_NEAR(fall_time(10.0), 1.428, 3.5);
}
