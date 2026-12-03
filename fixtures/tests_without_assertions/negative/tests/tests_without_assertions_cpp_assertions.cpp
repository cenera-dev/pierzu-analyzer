// tests_without_assertions negative: each test has one assertion the rule knows.
// Expected: no finding.
#include <cassert>
#include <cstdlib>
#include <stdexcept>

struct Sink {
    template <class T>
    Sink& operator<<(const T&) {
        return *this;
    }
};

#define TEST(suite, name) void suite##_##name()
#define SUEVE_TEST(suite, name) void suite##_##name()
#define CONCAT_NAMES(a, b) a##b
#define UNIQUE_NAME(a, b) CONCAT_NAMES(a, b)
#define TEST_CASE(...) static void UNIQUE_NAME(test_case_, __LINE__)()
#define SECTION(...) if (true)
#define BOOST_AUTO_TEST_CASE(name) void name()
#define EXPECT_EQ(a, b) ((void)((a) == (b)))
#define ASSERT_TRUE(condition) (Sink{} << (condition))
#define FAIL() Sink{}
#define ADD_FAILURE() Sink{}
#define CHECK(condition) ((void)(condition))
#define REQUIRE(condition) ((void)(condition))
#define BOOST_CHECK(condition) ((void)(condition))
#define BOOST_REQUIRE_EQUAL(a, b) ((void)((a) == (b)))
#define BOOST_TEST(condition) ((void)(condition))
#define SUEVE_EXPECT_EQ(a, b) ((void)((a) == (b)))
#define SUEVE_ASSERT_TRUE(condition) ((void)(condition))
#define SUEVE_FAIL() ((void)0)
#define SUEVE_ADD_FAILURE() ((void)0)
#define GTEST_FAIL() Sink{}
#define SUM_IS_THREE EXPECT_EQ(add(1, 2), 3)
#define GTEST_EXPECT_EQ(a, b) ((void)((a) == (b)))
#define ADD_FAILURE_AT(file, line) Sink{}
#define BOOST_FAIL(message) ((void)(message))
#define BOOST_ERROR(message) ((void)(message))
#define FAIL_CHECK(message) ((void)(message))
#define STATIC_REQUIRE(condition) static_assert(condition)
#define STATIC_CHECK(condition) static_assert(condition)

int add(int a, int b) {
    return a + b;
}

void sum_is(int a, int b, int sum) {
    EXPECT_EQ(add(a, b), sum);
}

TEST(Math, Expects) {
    EXPECT_EQ(add(1, 2), 3);
}

TEST(Math, AssertsWithAMessage) {
    ASSERT_TRUE(add(1, 2) == 3) << "sum";
}

TEST(Math, Fails) {
    if (add(1, 2) != 3) {
        FAIL() << "sum";
    }
}

TEST(Math, AddsAFailure) {
    if (add(1, 2) != 3) {
        ADD_FAILURE();
    }
}

TEST(Math, AssertsAtCompileTime) {
    static_assert(sizeof(int) >= 2);
    add(1, 2);
}

TEST(Math, Asserts) {
    assert(add(1, 2) == 3);
}

TEST(Math, Throws) {
    if (add(1, 2) != 3) {
        throw std::logic_error("sum");
    }
}

TEST(Math, ExpectsInALambda) {
    auto check = [] { EXPECT_EQ(add(1, 1), 2); };
    check();
}

TEST(Math, CallsAHelperThatExpects) {
    sum_is(1, 2, 3);
}

TEST_CASE("adds", "[math]") {
    CHECK(add(1, 2) == 3);
}

TEST_CASE("adds in a section") {
    int sum = add(1, 2);
    SECTION("the sum") {
        REQUIRE(sum == 3);
    }
}

BOOST_AUTO_TEST_CASE(adds_with_boost) {
    BOOST_CHECK(add(1, 2) == 3);
}

BOOST_AUTO_TEST_CASE(requires_with_boost) {
    BOOST_REQUIRE_EQUAL(add(1, 2), 3);
}

BOOST_AUTO_TEST_CASE(tests_with_boost) {
    BOOST_TEST(add(1, 2) == 3);
}

SUEVE_TEST(Sueve, Expects) {
    SUEVE_EXPECT_EQ(add(1, 2), 3);
}

SUEVE_TEST(Sueve, Asserts) {
    SUEVE_ASSERT_TRUE(add(1, 2) == 3);
}

SUEVE_TEST(Sueve, Fails) {
    if (add(1, 2) != 3) {
        SUEVE_FAIL();
    }
}

SUEVE_TEST(Sueve, AddsAFailure) {
    if (add(1, 2) != 3) {
        SUEVE_ADD_FAILURE();
    }
}

// Checks defined in another file, named by their first word.
void expect_total(int sum);
void CheckTotal(int sum);

TEST(Math, CallsACheckOfAnotherFile) {
    expect_total(add(1, 2));
}

TEST(Math, CallsANamedCheckOfAnotherFile) {
    CheckTotal(add(1, 2));
}

TEST(Math, EndsTheProgram) {
    if (add(1, 2) != 3) {
        std::abort();
    }
}

TEST(Math, FailsWithTheLongName) {
    if (add(1, 2) != 3) {
        GTEST_FAIL();
    }
}

TEST(Math, ExpectsWithTheLongName) {
    GTEST_EXPECT_EQ(add(1, 2), 3);
}

TEST(Math, AddsAFailureAtALine) {
    if (add(1, 2) != 3) {
        ADD_FAILURE_AT("math.cpp", 1);
    }
}

BOOST_AUTO_TEST_CASE(fails_with_boost) {
    if (add(1, 2) != 3) {
        BOOST_FAIL("sum");
    }
}

BOOST_AUTO_TEST_CASE(errs_with_boost) {
    if (add(1, 2) != 3) {
        BOOST_ERROR("sum");
    }
}

TEST_CASE("fails and goes on") {
    if (add(1, 2) != 3) {
        FAIL_CHECK("sum");
    }
}

TEST_CASE("requires at compile time") {
    STATIC_REQUIRE(sizeof(int) >= 2);
}

TEST_CASE("checks at compile time") {
    STATIC_CHECK(sizeof(int) >= 2);
}

TEST(Math, UsesAMacroWithoutArguments) {
    SUM_IS_THREE;
}
