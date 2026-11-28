use crate::Language;
use pierzu_core::{ParsedFile, Unit};

#[derive(Debug)]
pub struct Cpp;

impl Language for Cpp {
    fn name(&self) -> &'static str {
        "cpp"
    }

    /// Sources, headers, inline/template implementation files and C++20 module interfaces. `.h` is treated as
    /// C++: C++ projects use it for most headers, and the C++ grammar reads C headers too.
    fn extensions(&self) -> &'static [&'static str] {
        &[
            "cpp", "cc", "cxx", "c++", "hpp", "hh", "hxx", "h++", "h", "ipp", "inl", "tpp", "cppm",
            "ixx",
        ]
    }

    fn grammar(&self) -> tree_sitter::Language {
        tree_sitter_cpp::LANGUAGE.into()
    }

    fn function_units(&self, _file: &ParsedFile) -> Vec<Unit> {
        Vec::new()
    }
}
