#include <catch2/catch_test_macros.hpp>

#include "calc.hpp"

TEST_CASE("division by zero gives zero", "[calc]") {
    REQUIRE(divide(1, 0) == 0);
    REQUIRE(divide(9, 0) == 0);
}
