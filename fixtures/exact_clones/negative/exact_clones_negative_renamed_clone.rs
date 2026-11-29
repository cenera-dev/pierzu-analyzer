// exact_clones negative: same structure, but local names differ. That is a renamed clone (renamed_clones),
// not an exact clone.
// Expected: no findings.

pub fn classify(scores: &[u32]) -> [usize; 3] {
    let mut buckets = [0usize; 3];
    for &s in scores {
        let index = if s < 50 { 0 } else if s < 80 { 1 } else { 2 };
        buckets[index] += 1;
    }
    let total: usize = buckets.iter().sum();
    if total == 0 || buckets[2] > total {
        return [0, 0, 0];
    }
    buckets
}

pub fn grade(marks: &[u32]) -> [usize; 3] {
    let mut bins = [0usize; 3];
    for &m in marks {
        let slot = if m < 50 { 0 } else if m < 80 { 1 } else { 2 };
        bins[slot] += 1;
    }
    let all: usize = bins.iter().sum();
    if all == 0 || bins[2] > all {
        return [0, 0, 0];
    }
    bins
}
