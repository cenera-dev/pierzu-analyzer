pub fn retry_delay_ms(attempt: u32, base_ms: u64) -> u64 {
    let factor = 2u64.saturating_pow(attempt);
    let delay = base_ms.saturating_mul(factor);
    if delay > 30_000 {
        30_000
    } else {
        delay
    }
}
