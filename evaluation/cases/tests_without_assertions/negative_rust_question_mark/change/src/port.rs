pub fn parse_port(text: &str) -> Result<u16, std::num::ParseIntError> {
    text.trim().parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_spaces() -> Result<(), std::num::ParseIntError> {
        parse_port(" 8080 ")?;
        Ok(())
    }
}
