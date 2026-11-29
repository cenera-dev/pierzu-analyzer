// function_length negative: short functions only. Expected: no finding.
fn one() -> u32 {
    1
}

fn two() -> u32 {
    one() + one()
}
