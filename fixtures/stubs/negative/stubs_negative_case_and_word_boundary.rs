// stubs negative: the marker words are case-sensitive and need word boundaries.
// None of the comments below contains one of them as a whole, upper-case word.
// Expected: no findings.

pub fn plan(items: &[u32]) -> usize {
    // todo: lower case is not a marker
    // Fixme is mixed case
    // TODOS and TODOLIST are longer words
    // MYHACK, HACKATHON and XXXL are not whole words either
    /* FIXMEPLEASE is one word */
    items.len()
}
