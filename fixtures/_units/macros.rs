// Macros are opaque: functions written inside a macro are not units.
macro_rules! make_getter {
    ($name:ident) => {
        fn $name() -> u32 {
            0
        }
    };
}

make_getter!(zero);

thread_local! {
    static COUNTER: u32 = 0;
}

fn visible() {
    let _ = vec![1, 2, 3];
}
