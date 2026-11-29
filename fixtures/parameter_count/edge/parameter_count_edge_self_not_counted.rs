// parameter_count edge: no form of `self` counts, including `self: Box<Self>`
// (a `parameter` node whose pattern is `self`). Each method has 4 real parameters.
// Expected: no finding.
struct S;

impl S {
    fn by_ref(&self, a: u8, b: u8, c: u8, d: u8) {}
    fn by_mut(&mut self, a: u8, b: u8, c: u8, d: u8) {}
    fn by_value(self, a: u8, b: u8, c: u8, d: u8) {}
    fn by_mut_value(mut self, a: u8, b: u8, c: u8, d: u8) {}
    fn boxed(self: Box<Self>, a: u8, b: u8, c: u8, d: u8) {}
}
