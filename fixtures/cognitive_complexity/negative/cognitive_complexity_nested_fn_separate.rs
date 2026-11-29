// cognitive_complexity expected: no finding. outer = 8, inner = 9.
// A nested fn is its own unit and its content does NOT count toward the parent
// (adding them together would give 17, wrongly above warn 15). (nN) = nesting level.
fn outer(xs: &[i32]) -> i32 {
    fn inner(x: i32) -> i32 {
        if x > 0 { // +1 if (n0)
            for i in 0..x { // +2 for (n1)
                if i % 2 == 0 { // +3 if (n2)
                    return i;
                }
            }
        } else { // +1 else
            return 0;
        }
        while x > 100 && x < 200 { // +1 while (n0), +1 &&
            return 1;
        }
        x
    }
    let mut s = 0;
    for x in xs { // +1 for (n0)
        if *x > 0 { // +2 if (n1)
            while s > 10 { // +3 while (n2)
                s -= inner(*x);
            }
        } else if *x < -5 || s == 0 { // +1 else if, +1 ||
            s += 1;
        }
    }
    s
}
