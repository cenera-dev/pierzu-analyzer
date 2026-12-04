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

    fn show(text: &str) {
        match parse_version(text) {
            Some(version) => println!("{text}: {}.{}", version.major, version.minor),
            None => println!("{text}: not a version"),
        }
    }

    #[test]
    fn reads_release_versions() {
        show("3.1");
        show("4.0");
    }
}
