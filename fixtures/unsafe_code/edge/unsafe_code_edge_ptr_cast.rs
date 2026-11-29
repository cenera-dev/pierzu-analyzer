// unsafe_code edge: `as` casts to non-numeric types (raw pointers, references, trait
// objects) are not reported. Expected: no finding.
use std::fmt::Debug;

fn pointers(x: &u32) -> (*const u32, *mut u8, &dyn Debug) {
    let p = x as *const u32;
    let m = p as *mut u8;
    let r = x as &dyn Debug;
    (p, m, r)
}
