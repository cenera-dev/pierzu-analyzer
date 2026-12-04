use std::io::Write;

pub fn emit(writer: &mut impl Write, text: &str) -> std::io::Result<()> {
    writer.write_all(text.as_bytes())?;
    if let Err(_) = writer.flush() {}
    Ok(())
}
