// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_harness::fuzz::{Fuzz, Length, fuzz};
use std::path::Path;

/// Only the fixtures and from seed 1, so that every run of the tests reads the same cases.
#[test]
fn random_changes_of_real_code_never_panic() {
    let fuzzed = fuzz(&Fuzz {
        length: Length::Cases(40),
        first_seed: 1,
        seed_folders: vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")],
        failures_folder: Path::new(env!("CARGO_TARGET_TMPDIR")).join("fuzz-failures"),
    })
    .unwrap();
    assert_eq!(fuzzed.cases, 40);
    assert!(fuzzed.failures.is_empty(), "{}", fuzzed.failures.join("\n"));
}
