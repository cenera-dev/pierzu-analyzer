// stubs positive: a marker comment outside any function belongs to the file unit, whose name
// is the module path (here the file stem).
// Expected: 1 Info on line 5 in unit `stubs_comment_outside_function`.

// TODO: split this module once the parser lands
pub const VERSION: u32 = 1;

pub fn version() -> u32 {
    VERSION
}
