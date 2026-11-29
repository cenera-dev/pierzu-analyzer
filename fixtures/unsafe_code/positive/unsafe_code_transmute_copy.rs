// unsafe_code positive: a call to an imported `transmute_copy` is an Error; the `use`
// line is not a call. The enclosing `unsafe` block is a Warning.
// Expected: Warning line 7, Error line 8, unit unsafe_code_transmute_copy::copy_bits.
use std::mem::transmute_copy;

fn copy_bits(x: &u32) -> f32 {
    unsafe {
        transmute_copy::<u32, f32>(x)
    }
}
