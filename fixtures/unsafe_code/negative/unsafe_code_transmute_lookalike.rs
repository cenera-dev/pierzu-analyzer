// unsafe_code negative: calls whose last path segment is not exactly `transmute` or
// `transmute_copy`. Expected: no finding.
fn transmute_bytes(x: u32) -> u32 {
    x
}

mod codec {
    pub fn transmuted(x: u32) -> u32 {
        x
    }
}

fn caller(x: u32) -> u32 {
    transmute_bytes(x) + codec::transmuted(x)
}
