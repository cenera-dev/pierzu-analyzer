pub fn average_of_valid(values: &[f64]) -> Option<f64> {
    let valid: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if valid.is_empty() {
        return None;
    }
    Some(valid.iter().sum::<f64>() / valid.len() as f64)
}

pub fn mean_of_positive(samples: &[f64]) -> Option<f64> {
    let kept: Vec<f64> = samples.iter().copied().filter(|v| v.is_finite() && *v > 0.0).collect();
    if kept.is_empty() {
        return None;
    }
    Some(kept.iter().sum::<f64>() / kept.len() as f64)
}
