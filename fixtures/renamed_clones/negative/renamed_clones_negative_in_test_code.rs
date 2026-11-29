// renamed_clones negative: renamed clones inside `#[cfg(test)]` code are not candidates.
// Expected: no findings.

#[cfg(test)]
mod tests {
    fn make_users(n: usize) -> Vec<(u32, bool)> {
        let mut users = Vec::with_capacity(n);
        let mut id = 100u32;
        for i in 0..n {
            id = id.wrapping_mul(7).wrapping_add(i as u32);
            if id % 5 == 0 {
                users.push((id, i % 2 == 0));
            }
        }
        users
    }

    fn make_groups(count: usize) -> Vec<(u32, bool)> {
        let mut groups = Vec::with_capacity(count);
        let mut gid = 200u32;
        for k in 0..count {
            gid = gid.wrapping_mul(9).wrapping_add(k as u32);
            if gid % 4 == 0 {
                groups.push((gid, k % 3 == 0));
            }
        }
        groups
    }
}
