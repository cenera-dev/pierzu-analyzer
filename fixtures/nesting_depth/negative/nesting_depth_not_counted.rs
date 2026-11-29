// nesting_depth expected: no finding. outer = 2, inner = 3 (both below warn 4).
// Not counted: plain `{ }` blocks, control flow inside a macro's token tree, and a nested fn,
// which is its own unit (counting it inside outer would give 2 + 3 = 5).
fn outer(v: &[i32]) -> i32 {
    let mut s = 0;
    {
        {
            for x in v { // body depth 1
                if *x > 0 { // body depth 2
                    fn inner(x: i32) -> i32 {
                        for i in 0..x { // inner: body depth 1
                            if i > 2 { // inner: body depth 2
                                while i > 3 { // inner: body depth 3
                                    return i;
                                }
                            }
                        }
                        0
                    }
                    {
                        s += inner(*x);
                    }
                    println!("{}", if s > 0 { match s { _ => { if s > 1 { 1 } else { 0 } } } } else { 0 });
                }
            }
        }
    }
    s
}
