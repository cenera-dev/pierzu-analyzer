#include <gtest/gtest.h>

#include "label.hpp"

TEST(Label, ShowsCount) {
    EXPECT_EQ(label("Inbox", 3), "Inbox (3)");
}
