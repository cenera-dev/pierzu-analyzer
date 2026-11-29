// swallowed_errors negative: `.ok()` whose value is used (bound, or returned as the tail expression)
// is not an expression statement, so nothing is discarded.
// Expected: no findings.

pub fn parse_port(s: &str) -> Option<u16> {
    let port = s.parse().ok();
    port
}

pub fn parse_or_none(s: &str) -> Option<u16> {
    s.parse().ok()
}
