//! `pierzu` on real temporary git repositories: the baseline and the ratchet.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

mod around_parse_errors;
mod baseline;
mod ignored_macros;
mod metric_names;
mod ratchet;
mod scenarios;
mod stability;
mod support;
mod unmeasured;
