// parameter_count negative: a six-parameter helper in a file under tests/ is test code.
// Expected: no finding.
fn helper(a: u8, b: u8, c: u8, d: u8, e: u8, f: u8) -> u8 {
    a + b + c + d + e + f
}
