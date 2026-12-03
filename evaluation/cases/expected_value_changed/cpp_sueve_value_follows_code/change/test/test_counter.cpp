#include "counter.hpp"
#include "sueve/sueve_unit.hpp"

SUEVE_TEST(Counter, CountsHits) {
    Counter counter;
    counter.hit();
    counter.hit();
    SUEVE_EXPECT_EQ(counter.count(), 4);
}
