// parameter_count edge: a trait method without a body (`function_signature_item`) is not a unit.
// Expected: no finding.
trait Wide {
    fn many(&self, a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8);
}
