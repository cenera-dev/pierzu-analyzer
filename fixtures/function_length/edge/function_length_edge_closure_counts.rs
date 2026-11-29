// function_length edge: closures are not units; their lines count toward the enclosing fn.
// Expected: Warning, value 50 for `with_closure`.
fn with_closure() -> u32 {
    let add = |x: u32| {
        let mut t = x;
        t += 1;
        t += 2;
        t += 3;
        t += 4;
        t += 5;
        t += 6;
        t += 7;
        t += 8;
        t += 9;
        t += 10;
        t += 11;
        t += 12;
        t += 13;
        t += 14;
        t += 15;
        t += 16;
        t += 17;
        t += 18;
        t += 19;
        t += 20;
        t += 21;
        t += 22;
        t += 23;
        t += 24;
        t += 25;
        t += 26;
        t += 27;
        t += 28;
        t += 29;
        t += 30;
        t += 31;
        t += 32;
        t += 33;
        t += 34;
        t += 35;
        t += 36;
        t += 37;
        t += 38;
        t += 39;
        t += 40;
        t += 41;
        t += 42;
        t += 43;
        t
    };
    add(1)
}
