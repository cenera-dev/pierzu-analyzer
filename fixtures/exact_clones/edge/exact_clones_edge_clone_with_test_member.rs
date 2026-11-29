// exact_clones edge: a production function and a `#[test]` function share a body. Test code is not
// a candidate, so only one candidate is left and there is no group.
// Expected: no findings.

pub fn checksum(bytes: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for byte in bytes {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    if a == 0 && b == 0 {
        return 1;
    }
    (b << 16) | a
}

#[test]
fn checksum_inline_copy() {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for byte in bytes {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    if a == 0 && b == 0 {
        return 1;
    }
    (b << 16) | a
}
