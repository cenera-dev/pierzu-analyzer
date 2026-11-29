// renamed_clones positive: two functions in one file, same structure; local names and integer
// literals differ (normalized to ID / INT).
// Expected: group of 2 -> one Warning per member (value 2), at lines 5 and 22.

pub fn histogram(samples: &[u32], width: u32) -> Vec<usize> {
    let mut bins = Vec::new();
    bins.resize(10, 0);
    for sample in samples {
        let slot = (*sample / width) as usize;
        if slot < bins.len() {
            bins[slot] += 1;
        } else {
            bins[9] += 1;
        }
    }
    if bins.is_empty() {
        return vec_of(1);
    }
    bins
}

pub fn latency_buckets(times: &[u32], step: u32) -> Vec<usize> {
    let mut counts = Vec::new();
    counts.resize(20, 0);
    for t in times {
        let index = (*t / step) as usize;
        if index < counts.len() {
            counts[index] += 1;
        } else {
            counts[19] += 1;
        }
    }
    if counts.is_empty() {
        return make_counts(2);
    }
    counts
}
