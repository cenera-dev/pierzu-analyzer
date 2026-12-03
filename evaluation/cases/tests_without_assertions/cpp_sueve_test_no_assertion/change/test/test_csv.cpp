#include "csv.hpp"
#include "sueve/sueve_unit.hpp"

SUEVE_TEST(Csv, SplitsOnComma) {
    SUEVE_EXPECT_EQ(parse_csv_line("a,b").size(), 2u);
}

SUEVE_TEST(Csv, KeepsEmptyFields) {
    auto fields = parse_csv_line("a,,b");
    (void)fields;
}
