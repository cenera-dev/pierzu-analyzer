// renamed_clones negative (near-miss): renamed bodies that also differ in a primitive type
// (`u32` on line 6 vs `u64` on line 18). Primitive types are kept verbatim.
// Expected: no findings.

pub fn sum_digits(text: &str) -> usize {
    let mut acc: u32 = 0;
    for ch in text.chars() {
        if let Some(d) = ch.to_digit(10) {
            acc = acc.wrapping_add(d.into());
        } else if ch == '-' {
            acc = 0;
        }
    }
    acc as usize
}

pub fn digit_total(input: &str) -> usize {
    let mut total: u64 = 0;
    for c in input.chars() {
        if let Some(n) = c.to_digit(16) {
            total = total.wrapping_add(n.into());
        } else if c == '+' {
            total = 0;
        }
    }
    total as usize
}
