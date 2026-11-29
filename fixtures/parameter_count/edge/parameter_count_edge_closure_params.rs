// parameter_count edge: closures are not units, so a six-parameter closure is not measured;
// `outer` itself has no parameters. Expected: no finding.
fn outer() -> u8 {
    let f = |a: u8, b: u8, c: u8, d: u8, e: u8, g: u8| a + b + c + d + e + g;
    f(1, 2, 3, 4, 5, 6)
}
