// parameter_count positive: a trait impl method with `&self` + 7 parameters.
// The trait's signature (no body) is not a unit.
// Expected: one Error, value 7, unit parameter_count_trait_impl_method::<Point as Handler>::handle.
trait Handler {
    fn handle(&self, a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8);
}

struct Point;

impl Handler for Point {
    fn handle(&self, a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8) {}
}
