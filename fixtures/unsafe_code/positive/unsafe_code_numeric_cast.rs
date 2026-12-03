// unsafe_code positive: `as` casts to integer primitives of 32 bits or less are Info (possible truncation).
// Expected: Info on lines 4 to 9, unit unsafe_code_numeric_cast::convert.
fn convert(x: i64, y: f64) -> (u8, i32, u16, u32, i8, i16) {
    let a = x as u8;
    let b = y as i32;
    let c = x as u16;
    let d = x as u32;
    let e = x as i8;
    let f = x as i16;
    (a, b, c, d, e, f)
}
