pub fn decode(bytes: &[u8]) -> Option<String> {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        todo!("decode UTF-16 little endian")
    }
    String::from_utf8(bytes.to_vec()).ok()
}
