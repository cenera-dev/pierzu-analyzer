// unsafe_code negative: safe code, conversions without `as`. Expected: no finding.
fn add(a: u32, b: u32) -> u32 {
    a.wrapping_add(b)
}

fn widen(x: u8) -> u32 {
    u32::from(x)
}
