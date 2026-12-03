pub fn meters_to_feet(meters: f64) -> f64 {
    meters * 3.28084
}

pub fn widths_in_feet(widths: &[f64], margin: f64) -> Vec<f64> {
    let mut result = Vec::with_capacity(widths.len());
    for width in widths {
        if *width > margin {
            result.push(meters_to_feet(width - margin));
        }
    }
    result
}

pub fn heights_in_feet(heights: &[f64], margin: f64) -> Vec<f64> {
    let mut result = Vec::with_capacity(heights.len());
    for height in heights {
        if *height > margin {
            result.push(meters_to_feet(height + margin));
        }
    }
    result
}
