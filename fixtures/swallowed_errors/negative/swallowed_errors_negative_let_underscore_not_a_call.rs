// swallowed_errors negative: `let _ = <expr>;` where <expr> is not a call, method call or `?`
// (an identifier, a field access, an array literal).
// Expected: no findings.

pub fn drop_values(result: Result<u8, String>, pair: (u8, u8)) {
    let _ = result;
    let _ = pair.0;
    let _ = [1, 2, 3];
}
