// cyclomatic_complexity expected: opcode_name = 24 -> Error (above error 20).
// Counted: 1 base + 10 match arms after the first + 13 more marked below.
fn opcode_name(op: u8, wide: bool, signed: bool) -> &'static str {
    let base = match op {
        0 => "nop", // first arm: +0
        1 => "load",
        2 => "store",
        3 => "add",
        4 => "sub",
        5 => "mul",
        6 => "div",
        7 => "jmp",
        8 => "call",
        9 => "ret",
        _ => "unknown", // arms 1..=9 and _ : +10
    };
    if wide && signed { // +1 if, +1 &&
        return "wide-signed";
    } else if wide || signed { // +1 if, +1 ||
        return "partial";
    } else if op > 200 { // +1 if
        return "reserved";
    }
    let mut n = op;
    while n > 0 && n != 7 { // +1 while, +1 &&
        n /= 2;
    }
    for i in 0..n { // +1 for
        if i == 3 || i == 5 || i == 9 { // +1 if, +2 ||
            return "odd";
        }
    }
    if let Some(c) = base.chars().next() { // +1 if let
        return if c == 'u' { "?" } else { base }; // +1 if
    }
    base
}
