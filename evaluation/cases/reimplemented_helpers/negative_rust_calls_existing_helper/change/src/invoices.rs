use crate::pricing::total;

pub fn invoice_total(amounts: &[u32], rebate: u32) -> u32 {
    let gross = total(amounts, rebate);
    (gross + 50) / 100 * 100
}
