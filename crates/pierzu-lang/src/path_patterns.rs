//! Path globs written like `.gitignore` lines, relative to a base folder.

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct PathPatterns {
    matcher: Gitignore,
}

impl Default for PathPatterns {
    fn default() -> Self {
        Self {
            matcher: Gitignore::empty(),
        }
    }
}

impl PathPatterns {
    /// `patterns` are relative to `base`. Matching is case-sensitive on every platform, so a configuration means
    /// the same on every machine. The error names the pattern that is blank, a `#` comment or not a valid glob.
    pub fn new(base: &Path, patterns: &[String]) -> Result<Self, String> {
        let mut builder = GitignoreBuilder::new(base);
        for pattern in patterns {
            if pattern.trim().is_empty() || pattern.starts_with('#') {
                return Err(format!("bad path pattern {pattern:?}: it matches nothing"));
            }
            builder
                .add_line(None, pattern)
                .map_err(|error| format!("bad path pattern {pattern:?}: {error}"))?;
        }
        let matcher = builder
            .build()
            .map_err(|error| format!("bad path patterns: {error}"))?;
        Ok(Self { matcher })
    }

    /// Whether `relative` (a file path relative to the base, `/` separators) or a folder above it matches.
    pub fn matches(&self, relative: &str) -> bool {
        !self.matcher.is_empty()
            && self
                .matcher
                .matched_path_or_any_parents(relative, false)
                .is_ignore()
    }

    /// Whether the entry at `relative` (from the base) matches by itself, for a walk that doesn't enter the
    /// folders that match.
    pub fn matches_entry(&self, relative: &Path, is_dir: bool) -> bool {
        !self.matcher.is_empty()
            && !relative.as_os_str().is_empty()
            && self.matcher.matched(relative, is_dir).is_ignore()
    }

    pub fn is_empty(&self) -> bool {
        self.matcher.is_empty()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn patterns(lines: &[&str]) -> PathPatterns {
        let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
        PathPatterns::new(Path::new("repo"), &lines).unwrap()
    }

    #[test]
    fn folder_patterns_match_every_file_below() {
        let fixtures = patterns(&["fixtures/"]);
        assert!(fixtures.matches("fixtures/cyclomatic_complexity/a.rs"));
        assert!(fixtures.matches("crates/x/fixtures/a.rs"));
        assert!(!fixtures.matches("fixtures"));
        assert!(!fixtures.matches("src/fixtures.rs"));
    }

    #[test]
    fn anchored_and_glob_patterns_follow_gitignore_rules() {
        let set = patterns(&["/build.rs", "src/**/gen_*.rs", "!src/keep/gen_x.rs"]);
        assert!(set.matches("build.rs"));
        assert!(!set.matches("tools/build.rs"));
        assert!(set.matches("src/a/b/gen_y.rs"));
        assert!(!set.matches("src/keep/gen_x.rs"));
        assert!(!patterns(&[]).matches("anything.rs"));
    }

    #[test]
    fn entries_match_by_themselves() {
        let set = patterns(&["fixtures/"]);
        assert!(set.matches_entry(Path::new("fixtures"), true));
        assert!(set.matches_entry(&Path::new("crates").join("fixtures"), true));
        assert!(!set.matches_entry(Path::new("fixtures"), false));
        assert!(!set.matches_entry(&Path::new("fixtures").join("a.rs"), false));
        assert!(!set.matches_entry(Path::new(""), true));
    }

    #[test]
    fn invalid_globs_are_an_error_naming_the_pattern() {
        let error =
            PathPatterns::new(Path::new("repo"), &["src/[z-a].rs".to_string()]).unwrap_err();
        assert!(error.contains("\"src/[z-a].rs\""), "{error}");
        for silent in ["", "  ", "#generated/"] {
            let error = PathPatterns::new(Path::new("repo"), &[silent.to_string()]).unwrap_err();
            assert!(error.contains("matches nothing"), "{error}");
        }
    }
}
