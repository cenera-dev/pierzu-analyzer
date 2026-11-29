// unsafe_code edge: `static_cast` / `dynamic_cast` to pointer or reference types are not
// reported (only `static_cast` to a numeric primitive is). Expected: no finding.
struct Base {
    virtual ~Base() = default;
};
struct Derived : Base {};

const Base* up(const Derived* d) {
    const Base& r = static_cast<const Base&>(*d);
    const Derived* back = dynamic_cast<const Derived*>(&r);
    return static_cast<const Base*>(back);
}
