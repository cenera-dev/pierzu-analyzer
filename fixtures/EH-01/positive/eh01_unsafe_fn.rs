// EH-01 positive: an `unsafe fn` is a Warning (its body has no unsafe block).
// Expected: Warning on line 3, unit eh01_unsafe_fn::raw_read.
pub unsafe fn raw_read(p: *const u8) -> u8 {
    *p
}
