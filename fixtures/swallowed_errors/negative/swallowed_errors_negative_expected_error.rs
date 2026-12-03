// swallowed_errors negative: `let _ =` of a method call ending in `.expect_err(..)` or `.unwrap_err()` panics when
// there is no error: it checks for the error, it does not swallow it. Expected: no finding.
pub fn reject_empty_names(parse: fn(&str) -> Result<u8, String>) {
    let _ = parse("").expect_err("an empty name must fail");
    let _ = parse(" ").unwrap_err();
    let _ = (parse("  ")).unwrap_err();
}
