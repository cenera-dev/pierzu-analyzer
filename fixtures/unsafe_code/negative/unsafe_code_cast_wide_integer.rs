// unsafe_code negative: `as` to an integer of 64 bits or more, or to a pointer-sized integer, is not reported
// (most such casts widen; a narrowing `u128 as u64` is not reported either). Expected: no finding.
fn widen(x: u32, y: i32, z: u8, big: u128) -> (u64, i64, u128, i128, usize, isize, u64) {
    (x as u64, y as i64, x as u128, y as i128, z as usize, y as isize, big as u64)
}
