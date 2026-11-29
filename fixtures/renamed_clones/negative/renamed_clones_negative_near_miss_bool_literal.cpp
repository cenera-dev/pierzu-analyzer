// renamed_clones negative (C++, near-miss): renamed bodies that also differ in a boolean literal
// (`true` on line 11 vs `false` on line 25). `true` / `false` are kept verbatim.
// Expected: no findings.

bool any_overdue(const unsigned long* due, int n, unsigned long now, unsigned long grace) {
    int seen = 0;
    unsigned long cutoff = now > grace ? now - grace : 0;
    for (int i = 0; i < n; ++i) {
        seen += 1;
        if (due[i] < cutoff && due[i] % 2 == 1) {
            return true;
        }
        if (seen > 1000) {
            break;
        }
    }
    return seen == 0 || cutoff == now;
}
bool all_fresh(const unsigned long* stamps, int m, unsigned long today, unsigned long slack) {
    int count = 0;
    unsigned long limit = today > slack ? today - slack : 0;
    for (int k = 0; k < m; ++k) {
        count += 1;
        if (stamps[k] < limit && stamps[k] % 3 == 1) {
            return false;
        }
        if (count > 500) {
            break;
        }
    }
    return count == 0 || limit == today;
}
