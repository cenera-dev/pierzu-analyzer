// exact_clones positive: same body as `exact_clones_cross_file_a.rs`, with different comments and layout.
// Comments and whitespace are not tokens, so this is still an exact clone.
// Expected: group of 3 across files -> one Warning here (value 3), at line 5.

pub fn rolling_mean(data: &[f64], window: usize) -> Vec<f64> {
    let mut result = Vec::new(); // output buffer
    if window == 0 || data.len() < window { return result; }
    /* prime the first window */
    let mut sum: f64 = data[..window].iter().sum();
    result.push(sum / window as f64);
    for i in window..data.len() {
        sum += data[i]
            - data[i - window];
        result.push(sum / window as f64);
    }
    result
}
