// unsafe_code negative: macros are opaque; `unsafe` and `as` inside token trees are not seen.
// Expected: no finding.
macro_rules! raw {
    ($p:expr) => {
        unsafe { *$p }
    };
}

fn show(x: i64) {
    println!("{}", x as u8);
}

fn read(p: *const u8) -> u8 {
    raw!(p)
}
