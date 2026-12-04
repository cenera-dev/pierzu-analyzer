#[derive(Debug, PartialEq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

pub fn parse_version(text: &str) -> Option<Version> {
    let (major, minor) = text.split_once('.')?;
    Some(Version {
        major: major.parse().ok()?,
        minor: minor.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parses_to(text: &str, major: u32, minor: u32) {
        assert_eq!(parse_version(text), Some(Version { major, minor }));
    }

    #[test]
    fn parses_releases() {
        parses_to("1.0", 1, 0);
        parses_to("12.34", 12, 34);
    }
}
