// unsafe_code positive: `as` casts to integer primitives are Info (possible truncation).
// Expected: Info on lines 4, 5 and 6, unit unsafe_code_numeric_cast::convert.
fn convert(x: i64, y: f64) -> (u8, i32, usize) {
    let a = x as u8;
    let b = y as i32;
    let c = x as usize;
    (a, b, c)
}
