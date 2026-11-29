// panicking_shortcuts negative: only `.unwrap()`, `.expect(..)` and `panic!` count. Other macros that can
// panic (`assert!`, `unreachable!`) and other methods (`unwrap_err`, `expect_err`) are not listed.
// Conservative choice: not reported.
// Expected: no findings.

pub fn check(input: Result<u8, String>, flag: Option<bool>) -> String {
    assert!(flag.is_some(), "flag required");
    debug_assert_eq!(1 + 1, 2);
    if input.is_ok() {
        let n = input.unwrap_or(0);
        return n.to_string();
    }
    let reason = input.clone().unwrap_err();
    let _ = input.expect_err("must fail here");
    match flag {
        Some(true) => reason,
        Some(false) => String::new(),
        None => unreachable!(),
    }
}
