// unsafe_code negative: `as` to `f32` or `f64` is not reported. Expected: no finding.
fn average(total: u64, count: u32, rough: f64) -> (f64, f32) {
    let mean = total as f64 / count as f64;
    (mean, rough as f32)
}
