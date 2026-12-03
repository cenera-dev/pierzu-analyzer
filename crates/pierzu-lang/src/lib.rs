//! Language support: parsing with tree-sitter and extracting units (Rust, C++).

mod blanked_forms;
mod cpp;
mod discover;
mod export_macros;
mod ignore_comments;
mod ignored_macros;
mod ignored_text;
mod language;
mod limits;
mod lines_of_code;
mod load;
mod parse;
mod path_patterns;
mod paths;
mod pattern;
mod rust;
mod skipped_test;
mod suppression;
mod syntax;
mod test_assertions;
mod tokens;
mod walk;

pub use cpp::Cpp;
pub use discover::{DiscoverError, Discovery, SourceFile, discover, discover_ignoring};
pub use export_macros::ProjectMacros;
pub use ignored_macros::{IgnoredMacros, check_macro_name};
pub use language::{LANGUAGES, Language, language_for_path, language_named};
pub use limits::{Limit, Limits};
pub use lines_of_code::{CodeLines, production_lines_of_code};
pub use load::{Loaded, OverLimit, load};
pub use parse::{
    ParseError, ParseSettings, parse_file, parse_source, parse_source_with, read_source,
};
pub use path_patterns::PathPatterns;
pub use paths::project_root;
pub use pattern::{Pattern, PatternMatch, PatternQuery, pattern_query};
pub use rust::Rust;
pub use skipped_test::{Skip, SkippedTest};
pub use suppression::{LintSuppression, SuppressionKind};
pub use syntax::{
    BooleanOperator, ConstDeclaration, Construct, ConstructKind, Placeholder, Syntax, TokenRole,
};
pub use test_assertions::TestWithoutAssertion;
pub use tokens::{Stream, Token, file_tokens, tokens};
pub use walk::next_outside_subtree;
