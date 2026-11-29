// unsafe_code positive: calls to `transmute` are Errors, with or without a turbofish;
// the enclosing `unsafe` block is a Warning.
// Expected: Warning line 7, Error lines 8 and 9, unit unsafe_code_transmute::bits.
use std::mem;

fn bits(x: u32) -> (f32, f32) {
    unsafe {
        let a = std::mem::transmute::<u32, f32>(x);
        let b: f32 = mem::transmute(x);
        (a, b)
    }
}
