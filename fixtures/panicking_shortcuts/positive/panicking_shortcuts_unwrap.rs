// panicking_shortcuts positive: a `.unwrap()` method call panics on None / Err.
// Expected: 1 Warning on line 5 in `first_word`.

pub fn first_word(text: &str) -> &str {
    text.split_whitespace().next().unwrap()
}
