// cyclomatic_complexity edge: an or-pattern `A | B =>` is one arm; its `|` adds nothing extra.
// kind = 10 -> Warning. (Counting each `|` would wrongly give 15.)
fn kind(c: char, strict: bool) -> u8 {
    if strict && c.is_ascii() { // +1 if, +1 &&
        return 0;
    }
    if c == ' ' || c == '\t' || c == '\n' { // +1 if, +2 ||
        return 9;
    }
    for _ in 0..2 { // +1 for
        while strict { // +1 while
            break;
        }
    }
    match c {
        'a' | 'e' | 'i' | 'o' | 'u' => 1, // first arm: +0
        'y' | 'w' => 2,                   // +1 (one arm)
        _ => 3,                           // +1
    }
}
