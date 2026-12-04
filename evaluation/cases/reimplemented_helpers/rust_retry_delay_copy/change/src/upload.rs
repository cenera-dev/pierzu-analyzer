pub fn backoff_for_attempt(attempt: u32, initial_ms: u64) -> u64 {
    let factor = 2u64.saturating_pow(attempt);
    let delay = initial_ms.saturating_mul(factor);
    if delay > 60_000 {
        60_000
    } else {
        delay + 100
    }
}
