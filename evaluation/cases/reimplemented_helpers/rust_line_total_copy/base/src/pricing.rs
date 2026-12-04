pub fn total(prices: &[u32], discount: u32) -> u32 {
    let mut sum = 0;
    for price in prices {
        sum += price;
    }
    if sum > discount {
        sum -= discount;
    } else {
        sum = 0;
    }
    sum + sum / 5
}
