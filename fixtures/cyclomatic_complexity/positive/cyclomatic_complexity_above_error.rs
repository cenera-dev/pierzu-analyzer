// cyclomatic_complexity expected: opcode_name = 22 -> Error (above error 20).
// Counted: 1 base + 1 for the match (once, whatever the number of arms) + 20 more marked below.
fn opcode_name(op: u8, wide: bool, signed: bool) -> &'static str {
    let base = match op { // +1 match
        0 => "nop",
        1 => "load",
        2 => "store",
        3 => "add",
        4 => "sub",
        5 => "mul",
        6 => "div",
        7 => "jmp",
        8 => "call",
        9 => "ret",
        _ => "unknown",
    };
    if wide && signed { // +1 if, +1 &&
        return "wide-signed";
    } else if wide || signed { // +1 if, +1 ||
        return "partial";
    } else if op > 200 { // +1 if
        return "reserved";
    } else if op > 100 && op % 2 == 0 && op != 150 { // +1 if, +2 &&
        return "high-even";
    } else if op == 13 || op == 17 || op == 19 { // +1 if, +2 ||
        return "prime";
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
    if let Some(c) = base.chars().next() && c != 'n' { // +1 if let, +1 &&
        return if c == 'u' { "?" } else { base }; // +1 if
    }
    base
}
