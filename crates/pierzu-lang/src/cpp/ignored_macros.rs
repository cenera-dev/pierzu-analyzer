//! Macros Pierzu reads as blank space: the built-in calling conventions and the names the project lists.

use crate::IgnoredNames;

/// Read like listed names in every project, with [`CALLING_CONVENTION_KEYWORDS`]: the calling conventions of the Windows
/// and Vulkan headers, which the parser cannot read in a member declaration.
const BUILT_IN_MACROS: &[&str] = &[
    "APIENTRY",
    "APIPRIVATE",
    "CALLBACK",
    "NTAPI",
    "PASCAL",
    "STDMETHODCALLTYPE",
    "VKAPI_ATTR",
    "VKAPI_CALL",
    "VKAPI_PTR",
    "WINAPI",
];

/// The compiler words behind the calling conventions.
pub(crate) const CALLING_CONVENTION_KEYWORDS: &[&str] =
    &["__cdecl", "__fastcall", "__stdcall", "__vectorcall"];

#[derive(Debug, Clone)]
pub struct IgnoredMacros {
    names: IgnoredNames,
    /// Found in the project, not listed.
    found: Vec<String>,
}

impl Default for IgnoredMacros {
    fn default() -> Self {
        Self {
            names: IgnoredNames::of(built_in_names().map(String::from)),
            found: Vec::new(),
        }
    }
}

impl IgnoredMacros {
    /// These names and the built-in ones. Fails on a name that is not a plain ASCII identifier, or is a C++ keyword.
    pub fn new(names: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut macros = Self::default();
        for name in names {
            check_macro_name(&name)?;
            if KEYWORDS.contains(&name.as_str()) {
                return Err(format!("{name:?} is a C++ keyword, not a macro name"));
            }
            macros.names.insert(name);
        }
        Ok(macros)
    }

    pub(crate) fn names(&self) -> &IgnoredNames {
        &self.names
    }

    /// These names and the export macros `found` in the project: see [`crate::ProjectMacros`].
    pub(crate) fn with_found(&self, found: Vec<String>) -> Self {
        let mut names = self.names.clone();
        for name in &found {
            names.insert(name.clone());
        }
        Self { names, found }
    }

    /// In name order.
    pub fn found(&self) -> &[String] {
        &self.found
    }

    fn is_macro_name(name: &str) -> bool {
        is_plain_identifier(name) && !KEYWORDS.contains(&name)
    }

    /// A project that defines a contextual keyword as nothing does it for old compilers, not to mark an export.
    pub(crate) fn may_be_export_macro(name: &str) -> bool {
        Self::is_macro_name(name) && !CONTEXTUAL_KEYWORDS.contains(&name)
    }
}

const CONTEXTUAL_KEYWORDS: &[&str] = &["final", "import", "module", "override"];

fn built_in_names() -> impl Iterator<Item = &'static str> {
    BUILT_IN_MACROS
        .iter()
        .chain(CALLING_CONVENTION_KEYWORDS)
        .copied()
}

const KEYWORDS: &[&str] = &[
    "alignas",
    "alignof",
    "and",
    "and_eq",
    "asm",
    "auto",
    "bitand",
    "bitor",
    "bool",
    "break",
    "case",
    "catch",
    "char",
    "char16_t",
    "char32_t",
    "char8_t",
    "class",
    "co_await",
    "co_return",
    "co_yield",
    "compl",
    "concept",
    "const",
    "const_cast",
    "consteval",
    "constexpr",
    "constinit",
    "continue",
    "contract_assert",
    "decltype",
    "default",
    "delete",
    "do",
    "double",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "false",
    "float",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "not",
    "not_eq",
    "nullptr",
    "operator",
    "or",
    "or_eq",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "requires",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "thread_local",
    "throw",
    "true",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "unsigned",
    "using",
    "virtual",
    "void",
    "volatile",
    "wchar_t",
    "while",
    "xor",
    "xor_eq",
];

/// Fails on a name that is not a plain ASCII identifier.
pub fn check_macro_name(name: &str) -> Result<(), String> {
    if is_plain_identifier(name) {
        Ok(())
    } else {
        Err(format!(
            "{name:?} is not a macro name: use only the letters A-Z and a-z, digits and `_`, \
             and do not start with a digit"
        ))
    }
}

fn is_plain_identifier(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_identifiers_are_names() {
        for name in ["API", "_x9", "R", "override"] {
            assert!(IgnoredMacros::new([name.to_owned()]).is_ok(), "{name:?}");
        }
        for name in [
            "",
            " ",
            "1A",
            "A B",
            " A",
            "A\n",
            "A-B",
            "A()",
            "A::B",
            "A$",
            "$",
            "\u{e9}",
            "API\u{301}",
            "\u{b2}",
            "A\u{b2}",
            "\\u00e9",
            "A\\\nB",
            "\\\nA",
            "\u{feff}A",
            "\"A\"",
            "//A",
            "A/**/",
            "class",
            "and",
            "co_await",
            "char8_t",
        ] {
            assert!(IgnoredMacros::new([name.to_owned()]).is_err(), "{name:?}");
        }
    }

    #[test]
    fn built_in_names_are_always_read_and_can_also_be_listed() {
        let listed = IgnoredMacros::new(["WINAPI".to_owned(), "API".to_owned()]).unwrap();
        for macros in [IgnoredMacros::default(), listed.clone()] {
            for name in built_in_names() {
                assert!(macros.names().contains(name), "{name}");
                assert!(IgnoredMacros::is_macro_name(name), "{name}");
            }
        }
        assert!(listed.names().contains("API"));
        assert!(!IgnoredMacros::default().names().contains("API"));
    }
}
