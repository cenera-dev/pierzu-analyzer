#include <catch2/catch_test_macros.hpp>

#include "cart.hpp"

TEST_CASE("an empty cart costs nothing", "[cart]") {
    Cart cart;
    REQUIRE(cart.total() == 0);
}
