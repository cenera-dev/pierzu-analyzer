// fake_implementations edge (C++): what the rule leaves out (the reading that reports less): a parameter marked
// `[[maybe_unused]]` before or after its name, a negative number, a call of a constructor with `()`, a member
// defined outside its class (its declaration can be `virtual` in a header that this file does not show), a method
// of a class with a base class (it can override a virtual method without `override`), and an explicit
// specialization.
// Expected: no findings.

struct Report {};

class Cart {
public:
    int count(int kind) const;
};

struct Shape {
    virtual ~Shape() = default;
    virtual int corners(int side) const;
};

struct Square : Shape {
    int corners(int side) const { return 4; }
};

template <typename T>
bool is_numeric(const T& value);

int quiet([[maybe_unused]] int code) { return 0; }

int silent(int code [[maybe_unused]]) { return 0; }

int missing(int code) { return -1; }

Report build(int code) { return Report(); }

int Cart::count(int kind) const { return 0; }

template <>
bool is_numeric<int>(const int& value) {
    return true;
}
