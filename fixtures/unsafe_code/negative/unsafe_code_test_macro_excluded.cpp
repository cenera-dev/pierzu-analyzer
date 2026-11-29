// unsafe_code negative: casts inside a Google Test body are test code. Expected: no finding.
TEST(Casts, AreIgnoredInTests) {
    double d = 2.5;
    int i = (int)d;
    int j = static_cast<int>(d);
    const char* c = reinterpret_cast<const char*>(&i);
    EXPECT_EQ(i + j + c[0] * 0, 4);
}
