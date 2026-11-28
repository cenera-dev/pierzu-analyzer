// EH-01 edge: closures are not units; a cast inside one belongs to the enclosing fn.
// Expected: Info on line 4, unit eh01_edge_cast_in_closure::bytes.
fn bytes(v: &[u32]) -> Vec<u8> {
    v.iter().map(|x| *x as u8).collect()
}
