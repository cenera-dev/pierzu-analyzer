// parameter_count edge: `mut x`, `_` and `_x` parameters are ordinary parameters.
// Expected: Warning, value 5.
fn patterns(mut a: u8, _: u8, _b: u8, c: &u8, mut d: Vec<u8>) -> u8 {
    a += *c;
    d.push(a);
    a
}
