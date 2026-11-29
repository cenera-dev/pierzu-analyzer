// exact_clones positive: two functions in one file with identical bodies.
// Expected: group of 2 -> one Warning per member (value 2), at lines 4 and 21.

pub fn summarize(values: &[i64]) -> (i64, i64, i64) {
    let mut total = 0;
    let mut largest = i64::MIN;
    let mut count = 0;
    for v in values {
        if *v > largest {
            largest = *v;
        }
        total += *v;
        count += 1;
    }
    if count == 0 {
        return (0, 0, 0);
    }
    (total, largest, count)
}

pub fn summarize_again(values: &[i64]) -> (i64, i64, i64) {
    let mut total = 0;
    let mut largest = i64::MIN;
    let mut count = 0;
    for v in values {
        if *v > largest {
            largest = *v;
        }
        total += *v;
        count += 1;
    }
    if count == 0 {
        return (0, 0, 0);
    }
    (total, largest, count)
}
