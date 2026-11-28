// Namespaces, classes, out-of-class definitions, constructors, destructors and operators.
namespace geo::inner {

class Rect {
public:
    Rect(int w) : w_(w) {}
    ~Rect() {}
    int area(int);  // A declaration without a body is not a unit.
    bool operator==(const Rect& other) const { return w_ == other.w_; }
    Rect(const Rect&) = default;

    struct Node {
        void visit() {}
    };

    template <typename T>
    T get() { return T(); }

private:
    int w_;
};

int Rect::twice() const {
    auto doubled = [](int x) { return x * 2; };  // A lambda is part of `twice`.
    return doubled(w_);
}

}  // namespace geo::inner

namespace {
template <typename T>
void helper(T value) {}
}  // namespace

geo::inner::Rect::~Rect() {}
