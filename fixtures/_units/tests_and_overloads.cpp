// Test-macro bodies are test code, not units; overloads are numbered.
#include <gtest/gtest.h>

int add(int a, int b) { return a + b; }
double add(double a, double b) { return a + b; }
int add(int a, int b, int c) { return a + b + c; }

TEST(Math, Adds) { EXPECT_EQ(add(1, 2), 3); }
TEST_F(Fixture, Works) {}
BOOST_AUTO_TEST_CASE(boost_case) {}

#ifdef FEATURE
void conditional() {}
#endif

TEST_CASE("catch name", "[tag]") {
    struct Helper {
        void inside_test() {}
    };
    SECTION("section") {}
}

int& /* returns a reference */ commented_reference() { static int x; return x; }
bool operator /* equals */ ==(int, int) { return true; }
int (Member::*member_pointer())() { return nullptr; }

namespace geo {
struct Rect {
    void f();
};
void geo::Rect::f() {}
}  // namespace geo
