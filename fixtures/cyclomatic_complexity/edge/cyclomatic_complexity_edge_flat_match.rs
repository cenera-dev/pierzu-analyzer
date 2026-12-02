// cyclomatic_complexity edge: a match with two arms or more is one decision: +1, whatever the number of arms.
// Its guards still count. weekday = 10 -> Warning. (Counting each arm after the first would wrongly give 16.)
fn weekday(day: u8, short: bool) -> &'static str {
    let name = match day { // +1 match
        0 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        6 => "Saturday",
        _ => "unknown",
    };
    if short && name.len() > 3 && day < 7 { // +1 if, +2 &&
        return &name[..3];
    }
    if day > 6 || name.is_empty() { // +1 if, +1 ||
        return "?";
    }
    match day { // +1 match
        d if d == 0 || d == 6 => "weekend", // +1 guard, +1 ||
        _ => name,
    }
}
