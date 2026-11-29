// unsafe_code positive: `as` casts to numeric primitives are Info (possible truncation).
// Expected: Info on lines 4, 5, 6 and 7, unit unsafe_code_numeric_cast::convert.
fn convert(x: i64, y: f64) -> (u8, i32, usize, f32) {
    let a = x as u8;
    let b = y as i32;
    let c = x as usize;
    let d = y as f32;
    (a, b, c, d)
}
