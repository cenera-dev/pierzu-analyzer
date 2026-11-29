// unsafe_code edge: lambdas are not units; a cast inside one belongs to the enclosing function.
// Expected: Info on line 4, unit round_all.
int round_all(double a, double b) {
    auto f = [](double d) { return static_cast<int>(d); };
    return f(a) + f(b);
}
