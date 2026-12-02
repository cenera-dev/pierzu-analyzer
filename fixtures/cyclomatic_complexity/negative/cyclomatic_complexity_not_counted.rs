// cyclomatic_complexity expected: no finding. drain = 9 (below warn 10).
// Not counted: loop, `?`, else, return, break, continue, the closures themselves,
// && and || outside a condition, and anything inside a macro's token tree (assert!, println!).
fn drain(items: &mut Vec<i32>, limit: i32) -> Result<i32, String> {
    let mut sum = 0;
    loop {
        let Some(x) = items.pop() else { break }; // +1 let-else
        if x < 0 || x > limit { // +1 if, +1 ||
            continue;
        } else {
            sum += x;
        }
        let v: i32 = format!("{x}").parse().map_err(|_| "bad".to_string())?;
        assert!(v == x && v >= 0 || v < limit);
        println!("{}", if v > 0 { "pos" } else { "neg" });
        if sum > limit { // +1 if
            return Ok(sum);
        }
    }
    for i in 0..3 { // +1 for
        while i > sum && i < limit { // +1 while, +1 &&
            break;
        }
    }
    let check = |n: i32| n > 0 || n < -5; // +0: a || outside a condition
    if check(sum) { Ok(sum) } else { Err("none".into()) } // +1 if
}
