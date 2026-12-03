// fake_implementations negative (C++): a parameter the body reads, an unnamed parameter, a `virtual`,
// `override` or `final` method, `constexpr` and `consteval`, a function without parameters, and a body with a
// second statement.
// Expected: no findings.

struct Order {
    int items = 0;
};

int item_count(const Order& order) { return order.items; }

bool is_positive(int value) { return value > 0; }

int count(int) { return 0; }

int answer() { return 42; }

int none(void) { return 0; }

int checked(int code) {
    (void)code;
    return 0;
}

constexpr int max_items(int kind) { return 100; }

consteval int min_items(int kind) { return 1; }

class Shape {
public:
    virtual ~Shape() = default;
    virtual int corners(int side) const { return 0; }
    virtual int sides(int side) const { return 0; }
};

class Square : public Shape {
public:
    int corners(int side) const override { return 4; }
    int sides(int side) const final { return 4; }
};
