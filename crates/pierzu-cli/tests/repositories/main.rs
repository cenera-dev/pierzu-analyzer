//! `pierzu` on real temporary git repositories: the baseline, the ratchet and pull requests.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

mod baseline;
mod diff_size;
mod ratchet;
mod scenarios;
mod stability;
mod support;
