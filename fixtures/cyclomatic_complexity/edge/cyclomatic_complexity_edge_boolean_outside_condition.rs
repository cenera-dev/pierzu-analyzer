// cyclomatic_complexity edge: && and || count only inside the condition of an `if` or a `while`, or inside a
// match guard. A boolean that is stored, passed, returned or computed in a closure adds nothing, also when the
// closure is written in a condition. ready = 10 -> Warning. (Counting them all would wrongly give 15.)
fn ready(a: bool, b: bool, c: bool, items: &[i32]) -> bool {
    let both = a && b; // +0: stored
    let any = items.iter().any(|x| *x > 0 || c); // +0: in a closure
    if both && c { // +1 if, +1 &&
        return true;
    }
    if any || items.is_empty() { // +1 if, +1 ||
        return false;
    }
    if items.iter().all(|x| *x > 0 && *x < 9) { // +1 if; the && is in a closure: +0
        return false;
    }
    while a && !c { // +1 while, +1 &&
        break;
    }
    match items.len() { // +1 match
        n if n > 3 => return std::hint::black_box(a || b), // +1 guard; the || is passed: +0
        _ => {}
    }
    a && !c // +0: returned
}
