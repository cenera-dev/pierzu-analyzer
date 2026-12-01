/// Whether a path of a commit stays in the folder it is written to and is the name of a file on this system.
pub(crate) fn can_be_written(path: &str) -> bool {
    path.split('/')
        .all(|name| is_plain_name(name) && (cfg!(not(windows)) || is_windows_name(name)))
}

fn is_plain_name(name: &str) -> bool {
    !["", ".", ".."].contains(&name) && !name.eq_ignore_ascii_case(".git")
}

fn is_windows_name(name: &str) -> bool {
    let forbidden = |character: char| character < ' ' || "\\:<>\"|?*".contains(character);
    !name.contains(forbidden) && !name.ends_with(['.', ' ']) && !is_windows_device(name)
}

/// Windows opens a device for these names, also with an extension and in any folder.
fn is_windows_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end().to_ascii_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|device| {
        let number = stem.strip_prefix(device).map(str::parse::<char>);
        matches!(number, Some(Ok('1'..='9' | '¹' | '²' | '³')))
    });
    numbered || ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_that_leave_the_folder_are_refused() {
        for path in [
            "",
            "/a.rs",
            "../a.rs",
            "a/../../b.rs",
            "a//b.rs",
            "./a.rs",
            "a/",
            "a/..",
        ] {
            assert!(!can_be_written(path), "{path}");
        }
        for path in [".git/config", "a/.GIT/hooks/b"] {
            assert!(!can_be_written(path), "{path}");
        }
        for path in [
            "a.rs",
            "src/a b.rs",
            "src/ñ.rs",
            "..a/b..c.rs",
            ".gitignore",
            "a/.github/b.rs",
        ] {
            assert!(can_be_written(path), "{path}");
        }
    }

    #[test]
    fn names_that_no_system_allows() {
        for name in ["", ".", "..", ".git", ".Git"] {
            assert!(!is_plain_name(name), "{name}");
        }
    }

    #[test]
    fn names_that_windows_does_not_allow() {
        for name in [
            "C:",
            "C:a.rs",
            "a.rs:stream",
            "..\\a.rs",
            "a\\b.rs",
            ".git ",
            ".git.",
            "a\n.rs",
            "a?.rs",
        ] {
            assert!(!is_windows_name(name), "{name}");
        }
        for name in [
            "aux.h",
            "AUX",
            "con .rs",
            "nul.tar.gz",
            "com1.h",
            "LPT³.h",
            "conin$",
        ] {
            assert!(!is_windows_name(name), "{name}");
        }
        for name in [
            "auxiliary.h",
            "com0.h",
            "lpt0",
            "a\u{85}.rs",
            "com.h",
            "com10.h",
            "comet.rs",
            "console.rs",
            "lpt.rs",
            "a.aux",
        ] {
            assert!(is_windows_name(name), "{name}");
        }
    }
}
