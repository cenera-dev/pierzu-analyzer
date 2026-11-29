// unsafe_code positive: a numeric cast inside an inherent method.
// Expected: Info on line 9, unit unsafe_code_cast_in_method::Pixel::to_byte.
struct Pixel {
    v: u32,
}

impl Pixel {
    fn to_byte(&self) -> u8 {
        self.v as u8
    }
}
