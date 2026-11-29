// renamed_clones negative (near-miss): renamed bodies that also differ in a boolean literal
// (`true` on line 11 vs `false` on line 26). `true` / `false` are kept verbatim.
// Expected: no findings.

pub fn any_overdue(due: &[u64], now: u64, grace: u64) -> bool {
    let mut seen = 0;
    let cutoff = now.saturating_sub(grace);
    for d in due.iter().filter(|d| **d > 0) {
        seen += 1;
        if *d < cutoff && d.count_ones() > 1 {
            return true;
        }
        if seen > 1000 {
            break;
        }
    }
    seen == 0 || cutoff == now
}

pub fn all_fresh(stamps: &[u64], today: u64, slack: u64) -> bool {
    let mut count = 0;
    let limit = today.saturating_sub(slack);
    for s in stamps.iter().filter(|s| **s > 7) {
        count += 1;
        if *s < limit && s.count_ones() > 2 {
            return false;
        }
        if count > 500 {
            break;
        }
    }
    count == 0 || limit == today
}
