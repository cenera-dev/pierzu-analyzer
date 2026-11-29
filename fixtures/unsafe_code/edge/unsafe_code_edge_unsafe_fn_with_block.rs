// unsafe_code edge: an `unsafe fn` containing an `unsafe` block gives two findings.
// Expected: Warning on line 3 and Warning on line 4, unit unsafe_code_edge_unsafe_fn_with_block::get.
pub unsafe fn get(p: *const u8) -> u8 {
    unsafe { *p }
}
