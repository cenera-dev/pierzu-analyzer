// parameter_count positive: nine parameters, one per line (above error).
// Expected: Error, value 9, reported on the line of the name `nine`.
fn nine(
    a: u8,
    b: u8,
    c: u8,
    d: u8,
    e: u8,
    f: u8,
    g: u8,
    h: u8,
    i: u8,
) -> u8 {
    a + b + c + d + e + f + g + h + i
}
