// renamed_clones positive: renamed clone of `renamed_clones_renamed_cross_file_a.rs`, as a trait impl method.
// Expected: group of 2 across files -> one Warning here (value 2), at line 9,
// unit `renamed_clones_renamed_cross_file_b::<Client as Reconnect>::reconnect`.

pub struct Client;
pub trait Reconnect { fn reconnect(tries: u32, start: u64) -> Result<u64, String>; }

impl Reconnect for Client {
    fn reconnect(tries: u32, start: u64) -> Result<u64, String> {
        let mut wait = start;
        for n in 0..tries {
            if dial(n) {
                return Ok(wait);
            }
            wait = wait.saturating_mul(3).min(60_000);
            if wait == 0 {
                return Err(String::from("no wait"));
            }
        }
        Err(String::from("unreachable host"))
    }
}
