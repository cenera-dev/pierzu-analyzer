pub fn invoice_total(amounts: &[u32], rebate: u32) -> u32 {
    let mut sum = 0;
    for amount in amounts {
        sum += amount;
    }
    if sum > rebate {
        sum -= rebate;
    } else {
        sum = 0;
    }
    (sum + sum / 5 + 50) / 100 * 100
}
