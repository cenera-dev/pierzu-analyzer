// nesting_depth expected: poll_all = 6 -> Error (boundary: exactly at error 6).
// loop, if let, match arms and async blocks each add a level; `else if` does not.
// Finding line = the line of the deepest construct (the `while`).
fn poll_all(jobs: Vec<Option<u32>>) -> u32 {
    let mut done = 0;
    loop { // body depth 1
        for job in &jobs { // body depth 2
            if let Some(id) = job { // body depth 3
                match id { // arm bodies depth 4
                    0 => break,
                    _ => {
                        let fut = async { // body depth 5
                            while done < *id { // body depth 6 <- deepest
                                done += 1;
                            }
                        };
                        drop(fut);
                    }
                }
            } else if done > 100 { // else if: body still depth 3
                return done;
            }
        }
        break;
    }
    done
}
