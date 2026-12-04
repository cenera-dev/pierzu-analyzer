use std::fs::File;
use std::io::Write;

pub fn append(file: &mut File, line: &str) -> std::io::Result<()> {
    writeln!(file, "{line}")?;
    file.sync_all().ok();
    Ok(())
}
