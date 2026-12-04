//! The functions that a change adds to its base.

use super::file_pairs;
use super::unit_pairs::{Followed, UnitPairs, local_name};
use crate::{AnalyzedFile, Unit, UnitKind, without_number};
use std::collections::HashSet;

/// The functions of `change` whose qualified name `base` does not have, and that are not one of its functions moved or
/// renamed, in the order of `change`. A name is compared without its number, so that a new overload is not new. A
/// function is also not new when a base function with its name in the file is gone: a Rust function that moves to another
/// file and changes there gets another module path.
pub fn new_functions<'a>(
    base: &[AnalyzedFile],
    change: &'a [AnalyzedFile],
) -> Vec<(&'a AnalyzedFile, &'a Unit)> {
    let (before, now) = (names(base), names(change));
    let gone: HashSet<&str> = base
        .iter()
        .flat_map(|file| file.units().iter().map(move |unit| (file, unit)))
        .filter(|(_, unit)| !now.contains(without_number(&unit.name)))
        .map(|(file, unit)| local_name(file, unit))
        .collect();
    let mut named_new = Vec::new();
    for (file, analyzed) in change.iter().enumerate() {
        for (index, unit) in analyzed.units().iter().enumerate() {
            let is_named_new = unit.kind == UnitKind::Function
                && !before.contains(without_number(&unit.name))
                && !gone.contains(local_name(analyzed, unit));
            if is_named_new {
                named_new.push((file, index));
            }
        }
    }
    if named_new.is_empty() {
        return Vec::new();
    }
    let files = file_pairs::pair(base, change);
    let units = UnitPairs::new(base, change, &files, Followed::Every);
    named_new
        .into_iter()
        .filter(|&(file, index)| !units.has_origin(file, index))
        .map(|(file, index)| (&change[file], &change[file].units()[index]))
        .collect()
}

fn names(files: &[AnalyzedFile]) -> HashSet<&str> {
    let units = files.iter().flat_map(AnalyzedFile::units);
    units.map(|unit| without_number(&unit.name)).collect()
}
