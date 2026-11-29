// function_length edge: blank, `//` and `/* */` lines inside the body do not count;
// a code line with a trailing comment does. Expected: Warning, value 50.
fn commented() -> u32 {
    // a line comment
    let mut total = 0;

    total += 1;
    total += 2;
    total += 3;
    total += 4;
    total += 5;

    // another comment line
    total += 6;
    total += 7;
    total += 8; // trailing comment: the line still counts
    total += 9;
    total += 10;
    total += 11;
    total += 12;
    total += 13;
    total += 14;
    total += 15;

    // another comment line
    total += 16;
    total += 17;
    total += 18;
    total += 19;
    total += 20;
    total += 21;
    total += 22;
    total += 23; // trailing comment: the line still counts
    total += 24;
    total += 25;

    // another comment line
    total += 26;
    total += 27;
    total += 28;
    total += 29;
    total += 30;
    total += 31;
    total += 32;
    total += 33;
    total += 34;
    total += 35;

    // another comment line
    total += 36;
    total += 37;
    total += 38; // trailing comment: the line still counts
    total += 39;
    total += 40;
    total += 41;
    total += 42;
    total += 43;
    total += 44;
    total += 45;
    /* a block comment
       spanning three lines
       still not code */
    total += 100;
    total
}
