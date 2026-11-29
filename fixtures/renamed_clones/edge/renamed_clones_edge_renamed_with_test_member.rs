// renamed_clones edge: a production function and a renamed copy inside `#[cfg(test)]`. Test code is not a
// candidate, so only one candidate is left and there is no group.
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

#[cfg(test)]
mod tests {
    fn reference_sum(data: &[u8]) -> u32 {
        let mut lo: u32 = 1;
        let mut hi: u32 = 0;
        for d in data {
            lo = (lo + *d as u32) % 65521;
            hi = (hi + lo) % 65521;
        }
        if lo == 0 && hi == 0 {
            return 1;
        }
        (hi << 16) | lo
    }
}
