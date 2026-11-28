//! Command-line interface: commands, pierzu.toml and exit codes.

use std::process::ExitCode;

/// Exit code for a tool error (bad config, git failure, nothing to run).
const TOOL_ERROR: u8 = 2;

fn main() -> ExitCode {
    // Until the first command lands, fail loudly so no CI gate mistakes a no-op for a passing check.
    eprintln!("pierzu: no commands are implemented yet");
    ExitCode::from(TOOL_ERROR)
}
