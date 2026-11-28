use crate::{Cpp, Rust};
use std::path::Path;

/// Everything Pierzu needs to know about one programming language. Code above this crate never looks at a
/// language's node kinds; it asks through this trait.
pub trait Language: Send + Sync + std::fmt::Debug {
    /// Short lowercase name, used in output (e.g. `"rust"`).
    fn name(&self) -> &'static str;
    /// File extensions without the dot, lowercase; matched case-insensitively (`.CPP` is C++).
    fn extensions(&self) -> &'static [&'static str];
    fn grammar(&self) -> tree_sitter::Language;
}

/// Every supported language. The extension lists must not overlap.
pub static LANGUAGES: &[&dyn Language] = &[&Rust, &Cpp];

/// The language that handles `path`, chosen by its extension.
pub fn language_for_path(path: &Path) -> Option<&'static dyn Language> {
    let extension = path.extension()?.to_str()?;
    LANGUAGES.iter().copied().find(|language| {
        language
            .extensions()
            .iter()
            .any(|known| known.eq_ignore_ascii_case(extension))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_for(path: &str) -> Option<&'static str> {
        language_for_path(Path::new(path)).map(|language| language.name())
    }

    #[test]
    fn picks_the_language_by_extension() {
        assert_eq!(name_for("src/main.rs"), Some("rust"));
        for path in [
            "a.cpp", "a.cc", "a.cxx", "a.c++", "a.hpp", "a.h", "a.inl", "a.ixx",
        ] {
            assert_eq!(name_for(path), Some("cpp"), "{path}");
        }
    }

    #[test]
    fn extensions_match_in_any_case() {
        assert_eq!(name_for("lib.RS"), Some("rust"));
        assert_eq!(name_for("A.CPP"), Some("cpp"));
        assert_eq!(name_for("a.H"), Some("cpp"));
    }

    #[test]
    fn other_files_have_no_language() {
        for path in ["README.md", "Makefile", "a.c", ".rs", "a.rs.bak"] {
            assert_eq!(name_for(path), None, "{path}");
        }
    }

    #[test]
    fn extension_lists_are_lowercase_and_do_not_overlap() {
        let mut all: Vec<&str> = LANGUAGES
            .iter()
            .flat_map(|l| l.extensions())
            .copied()
            .collect();
        for extension in &all {
            assert_eq!(*extension, extension.to_ascii_lowercase(), "{extension}");
        }
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }
}
