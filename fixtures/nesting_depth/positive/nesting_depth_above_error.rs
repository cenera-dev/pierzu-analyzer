// nesting_depth expected: deep = 7 -> Error (above error 6).
// Finding line = the line of the deepest construct (the innermost `if`).
fn deep(a: &[Vec<Vec<i32>>]) -> i32 {
    let mut s = 0;
    for x in a { // body depth 1
        for y in x { // body depth 2
            for z in y { // body depth 3
                if *z > 0 { // body depth 4
                    while s < *z { // body depth 5
                        loop { // body depth 6
                            if s % 2 == 0 { // body depth 7 <- deepest
                                s += 1;
                            }
                            break;
                        }
                        s += 1;
                    }
                }
            }
        }
    }
    s
}
