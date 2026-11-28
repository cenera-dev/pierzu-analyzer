// IN-01 edge: `unreachable!` is NOT reported in P0 (legitimate in exhaustive matches).
// Expected: no findings.

pub fn quadrant(x: i32, y: i32) -> u8 {
    match (x >= 0, y >= 0) {
        (true, true) => 1,
        (false, true) => 2,
        (false, false) => 3,
        (true, false) => 4,
        #[allow(unreachable_patterns)]
        _ => unreachable!(),
    }
}
