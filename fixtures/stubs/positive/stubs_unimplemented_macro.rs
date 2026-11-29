// stubs positive: the `unimplemented!` macro in a trait impl method.
// Expected: 1 Error on line 8 in `<Png as Encoder>::encode`.
pub trait Encoder { fn encode(&self, data: &[u8]) -> Vec<u8>; }
pub struct Png;

impl Encoder for Png {
    fn encode(&self, data: &[u8]) -> Vec<u8> {
        unimplemented!("png encoding for {} bytes", data.len())
    }
}
