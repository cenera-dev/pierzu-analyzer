#include <catch2/catch_test_macros.hpp>

#include "cart.hpp"

TEST_CASE("an empty cart costs nothing", "[cart]") {
    Cart cart;
    REQUIRE(cart.total() == 0);
}

TEST_CASE("items can be added", "[cart]") {
    Cart cart;
    SECTION("one item") {
        cart.add(Item{1, 1});
    }
    SECTION("many items") {
        for (int i = 0; i < 10; ++i) {
            cart.add(Item{i, 1});
        }
    }
}
