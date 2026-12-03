pub fn round_cents(amount: f64) -> i64 {
    (amount * 100.0).floor() as i64
}
