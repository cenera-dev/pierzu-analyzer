//! Clone groups that did not exist in the base, or that have more members.

use super::unit_pairs::{Origin, UnitId, UnitPairs};
use super::{ComparedCode, Regression};
use crate::Finding;
use std::collections::{BTreeMap, HashMap, HashSet};

struct Group<'a> {
    /// A suppressed member counts, but has no finding.
    size: f64,
    members: Vec<&'a Finding>,
    units: HashSet<UnitId>,
}

type Groups<'a> = BTreeMap<(&'static str, &'a str), Group<'a>>;

fn groups<'a>(code: &ComparedCode<'a>, unit_of: impl Fn(&Finding) -> Option<UnitId>) -> Groups<'a> {
    let mut groups = Groups::new();
    for finding in code.findings {
        let Some(hash) = finding.clone_group() else {
            continue;
        };
        let group = groups
            .entry((finding.metric(), hash))
            .or_insert_with(|| Group {
                size: finding.value(),
                members: Vec::new(),
                units: HashSet::new(),
            });
        group.members.push(finding);
        group.units.extend(unit_of(finding));
    }
    groups
}

pub(super) fn regressions<'a>(
    base: &ComparedCode,
    change: &ComparedCode<'a>,
    units: &UnitPairs,
) -> Vec<Regression<'a>> {
    let before = groups(base, |finding| units.base_unit(finding));
    let mut by_unit: HashMap<UnitId, Vec<&Group>> = HashMap::new();
    for group in before.values() {
        for &unit in &group.units {
            by_unit.entry(unit).or_default().push(group);
        }
    }
    groups(change, |finding| units.change_unit(finding))
        .into_iter()
        .filter_map(|(key, group)| {
            let (_, hash) = key;
            if is_untouched(&group, units) {
                return None;
            }
            let normalized = change.blocks.normalized(hash);
            let has_more = change.blocks.count(normalized) > base.blocks.count(normalized);
            if !has_more || was_edited_together(&group, &by_unit, units) {
                return None;
            }
            let finding = shown_member(&group, units)?;
            let known = before.get(&key).filter(|known| known.size < group.size);
            Some(match known {
                Some(known) => Regression::worse(finding, known.size),
                None => Regression::new(finding),
            })
        })
        .collect()
}

fn is_untouched(group: &Group, units: &UnitPairs) -> bool {
    group
        .units
        .iter()
        .all(|&unit| matches!(units.origin(unit), Origin::SameText(_)))
}

/// Whether the change edited all of the members of a base group, so that they are copies again.
fn was_edited_together(
    group: &Group,
    by_unit: &HashMap<UnitId, Vec<&Group>>,
    units: &UnitPairs,
) -> bool {
    let origins: Option<Vec<UnitId>> = group
        .units
        .iter()
        .map(|&unit| match units.origin(unit) {
            Origin::Changed(origin) => Some(origin),
            _ => None,
        })
        .collect();
    let Some(origins) = origins else {
        return false;
    };
    let of_first = origins.first().and_then(|first| by_unit.get(first));
    of_first.into_iter().flatten().any(|known| {
        group.size <= known.size && origins.iter().all(|origin| known.units.contains(origin))
    })
}

/// A member that the change added, or else one that it edited.
fn shown_member<'a>(group: &Group<'a>, units: &UnitPairs) -> Option<&'a Finding> {
    let rank = |finding: &&&Finding| match units.change_unit(finding).map(|unit| units.origin(unit))
    {
        None | Some(Origin::None) => 0,
        Some(Origin::Changed(_)) => 1,
        Some(Origin::SameText(_)) => 2,
    };
    group.members.iter().min_by_key(rank).copied()
}
