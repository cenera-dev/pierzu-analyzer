// parameter_count positive: six parameters on a method defined in a class body.
// Expected: Warning, value 6, unit Builder::set.
class Builder {
public:
    void set(int a, int b, int c, int d, int e, int f) {
        total_ = a + b + c + d + e + f;
    }

private:
    int total_ = 0;
};
