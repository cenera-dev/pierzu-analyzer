// fake_implementations positive (C++): each function returns one constant and never reads a named parameter.
// Expected: 1 Info at the name of each function.

struct Order {};
struct Report {};

int shipping_cost(const Order& order) { return 0; }

double discount(const Order& order) { return 0.5; }

const char* label(int code) { return ""; }

char grade(int score) { return 'A'; }

bool is_valid(const Order& order) { return true; }

bool is_late(const Order& order) { return false; }

const Order* find(int id) { return nullptr; }

Report build(const Order& order) { return {}; }

Report summary(const Order& order) { return Report{}; }

int ratio(int total, int parts) { return 1; }

int partly(int, int size) { return 0; }

template <typename T>
T zero(const T& value) {
    return T{};
}

class Cart {
public:
    int count(int kind) const { return 0; }
};

namespace shop {
int tax(int price) { return 0; }
}
