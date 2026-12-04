#include "queue.hpp"
#include "sueve/sueve_unit.hpp"

SUEVE_TEST(Queue, KeepsOrder) {
    Queue queue;
    queue.push(1);
    queue.push(2);
    SUEVE_EXPECT_EQ(queue.pop(), 1);
    SUEVE_EXPECT_EQ(queue.pop(), 2);
    SUEVE_EXPECT_TRUE(queue.empty());
}
