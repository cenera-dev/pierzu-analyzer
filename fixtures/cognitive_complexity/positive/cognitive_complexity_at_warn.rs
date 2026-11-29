// cognitive_complexity expected: walk = 15 -> Warning (boundary: exactly at warn 15).
// Each comment shows the increment; (nN) = nesting level at that construct.
fn walk(items: &[i32], limit: i32) -> i32 {
    let mut total = 0;
    for x in items { // +1 for (n0)
        if *x > limit { // +2 if (n1)
            while total > 0 { // +3 while (n2)
                total -= 1;
            }
        } else if *x == 0 { // +1 else if (flat)
            total += 1;
        } else { // +1 else (flat)
            total += 2;
        }
    }
    if total > 10 { // +1 if (n0)
        match total { // +2 match (n1); arms add nothing
            11 => total += 1,
            _ => total -= 1,
        }
    }
    loop { // +1 loop (n0)
        if total < 0 || limit < 0 { // +2 if (n1), +1 for the || sequence
            break; // unlabeled break: +0
        }
        total -= 1;
    }
    total
}
