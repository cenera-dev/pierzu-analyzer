// cognitive_complexity edge: a closure adds 0 itself, but its body is nested one level deeper
// (closures in an iterator chain). evens = 15 -> Warning. (nN) = nesting level.
fn evens(rows: &[Vec<i32>], limit: i32) -> Vec<i32> {
    for row in rows { // +1 for (n0)
        row.iter().for_each(|v| {
            if *v < -limit { // +3 if (n2: for body, then closure body)
                println!("low");
            }
        });
    }
    rows.iter()
        .flat_map(|row| row.iter())
        .filter(|v| {
            if **v > limit { // +2 if (n1)
                false
            } else if **v % 2 == 0 { // +1 else if
                true
            } else { // +1 else
                false
            }
        })
        .map(|v| {
            let mut x = *v;
            while x > 100 { // +2 while (n1)
                if x % 3 == 0 { // +3 if (n2)
                    x /= 3;
                }
                x -= 1;
            }
            x
        })
        .filter(|x| match x { 0 => false, _ => true }) // +2 match (n1)
        .collect()
}
