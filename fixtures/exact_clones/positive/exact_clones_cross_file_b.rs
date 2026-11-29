// exact_clones positive: same body as `exact_clones_cross_file_a.rs`, here as a method of an inherent impl.
// Expected: group of 3 across files -> one Warning here (value 3), at line 7.

pub struct Series;

impl Series {
    pub fn smooth(data: &[f64], window: usize) -> Vec<f64> {
        let mut result = Vec::new();
        if window == 0 || data.len() < window {
            return result;
        }
        let mut sum: f64 = data[..window].iter().sum();
        result.push(sum / window as f64);
        for i in window..data.len() {
            sum += data[i] - data[i - window];
            result.push(sum / window as f64);
        }
        result
    }
}
