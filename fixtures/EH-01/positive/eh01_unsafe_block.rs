// EH-01 positive: an `unsafe` block is a Warning.
// Expected: Warning on line 4, unit eh01_unsafe_block::read_raw.
fn read_raw(p: *const u8) -> u8 {
    unsafe { *p }
}
