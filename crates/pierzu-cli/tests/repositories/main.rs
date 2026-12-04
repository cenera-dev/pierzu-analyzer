//! `pierzu` on temporary repositories.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

mod around_parse_errors;
mod built_in_macros;
mod export_macros;
mod ignored_macros;
mod metric_names;
mod safety_limits;
mod scenarios;
mod stability;
mod support;
mod temp_repo;
