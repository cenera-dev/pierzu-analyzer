// exact_clones negative: identical bodies inside `#[cfg(test)]` code are not candidates.
// Expected: no findings.

#[cfg(test)]
mod tests {
    fn build_fixture(size: usize) -> Vec<u64> {
        let mut out = Vec::with_capacity(size);
        let mut seed = 17u64;
        for i in 0..size {
            seed = seed.wrapping_mul(31).wrapping_add(i as u64);
            if seed % 3 == 0 {
                out.push(seed / 3);
            }
        }
        out
    }

    fn build_other_fixture(size: usize) -> Vec<u64> {
        let mut out = Vec::with_capacity(size);
        let mut seed = 17u64;
        for i in 0..size {
            seed = seed.wrapping_mul(31).wrapping_add(i as u64);
            if seed % 3 == 0 {
                out.push(seed / 3);
            }
        }
        out
    }
}
