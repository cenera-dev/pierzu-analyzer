// unsafe_code negative: only `unsafe` blocks, `unsafe fn` and `unsafe impl` count;
// an `unsafe trait` declaration does not. Expected: no finding.
pub unsafe trait Zeroable {}
