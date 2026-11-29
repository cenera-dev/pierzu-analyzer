// parameter_count positive: an out-of-class method with eight parameters inside a namespace.
// Expected: Error, value 8, unit geo::Rect::scale.
namespace geo {

void Rect::scale(double a, double b, double c, double d, double e, double f, double g, double h) {
    w_ = a * b * c * d * e * f * g * h;
}

}  // namespace geo
