//! Development tool: runs every metric on its fixtures and compares with the expected findings.

use std::process::ExitCode;

fn main() -> ExitCode {
    // Until fixture running exists, fail loudly so no CI step mistakes a no-op for passing fixtures.
    eprintln!("pierzu-harness: fixture running is not implemented yet");
    ExitCode::FAILURE
}
