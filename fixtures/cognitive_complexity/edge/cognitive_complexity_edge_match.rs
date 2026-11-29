// cognitive_complexity edge: a match adds +1 + nesting once for the whole match; its arms add nothing.
// eval = 15 -> Warning. (nN) = nesting level.
fn eval(op: char, a: i64, b: i64, checked: bool) -> i64 {
    let r = match op { // +1 match (n0); six arms, +0
        '+' => a + b,
        '-' => a - b,
        '*' => a * b,
        '/' => a / b,
        '%' => a % b,
        _ => 0,
    };
    if checked { // +1 if (n0)
        match r.signum() { // +2 match (n1)
            -1 => return 0,
            0 => return 1,
            _ => {}
        }
        for _ in 0..3 { // +2 for (n1)
            match op { // +3 match (n2)
                '/' => {
                    if b == 0 { // +4 if (n3, inside an arm body)
                        return 0;
                    }
                }
                _ => break,
            }
        }
    }
    while a < 0 && b < 0 { // +1 while (n0), +1 &&
        break;
    }
    r
}
