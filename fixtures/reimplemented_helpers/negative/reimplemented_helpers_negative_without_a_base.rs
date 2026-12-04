pub fn total(items: &[u32], discount: u32) -> u32 {
    let mut sum = 0;
    for item in items {
        if *item > 100 {
            sum += item / 2;
        } else {
            sum += item * 2;
        }
    }
    if sum > discount {
        sum -= discount;
    }
    let floor = discount / 4;
    if sum < floor {
        sum = floor;
    }
    sum + sum / 10
}

pub fn total_minus_tax(items: &[u32], discount: u32) -> u32 {
    let mut sum = 0;
    for item in items {
        if *item > 100 {
            sum += item / 2;
        } else {
            sum += item * 2;
        }
    }
    if sum > discount {
        sum -= discount;
    }
    let floor = discount / 4;
    if sum < floor {
        sum = floor;
    }
    sum - sum / 10
}
