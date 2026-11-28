// DU-02 positive: renamed clone of `du02_renamed_cross_file_b.rs` (names and string literals differ).
// Expected: group of 2 across files -> one Warning here (value 2), at line 4.

pub fn connect(attempts: u32, base: u64) -> Result<u64, String> {
    let mut delay = base;
    for attempt in 0..attempts {
        if try_open(attempt) {
            return Ok(delay);
        }
        delay = delay.saturating_mul(2).min(30_000);
        if delay == 0 {
            return Err(String::from("zero delay"));
        }
    }
    Err(String::from("gave up"))
}
