// unsafe_code positive: a cast in a method defined in a class inside a namespace.
// Expected: Info on line 7, unit geo::Rect::area.
namespace geo {
class Rect {
public:
    int area() const {
        return static_cast<int>(w_ * h_);
    }

private:
    double w_ = 0;
    double h_ = 0;
};
}  // namespace geo
