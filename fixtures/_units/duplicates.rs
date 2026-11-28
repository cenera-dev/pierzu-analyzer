// The same qualified name twice in one file gets `#2`, `#3` in source order.
struct Clock;

#[cfg(unix)]
impl Clock {
    fn now() -> u64 {
        1
    }
}

#[cfg(windows)]
impl Clock {
    fn now() -> u64 {
        2
    }
}

#[cfg(target_os = "wasi")]
impl Clock {
    fn now() -> u64 {
        3
    }
}

fn now() {}

// Impls that differ only in generic arguments are told apart by `#N` (generic arguments are dropped).
struct Id;

impl From<u8> for Id {
    fn from(_: u8) -> Self {
        Id
    }
}

impl From<String> for Id {
    fn from(_: String) -> Self {
        Id
    }
}

// Raw identifiers lose their `r#` prefix, so `#` only starts a suffix.
fn r#match() {}
