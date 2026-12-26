//! The rule the targets of one specification keep together ("controlled by different players", "with total power 10 or
//! less"), judged again as the spell or ability resolves (CR 608.2b): a target that breaks it by then is illegal.

use mtg_cards::refs::{TargetSet, Targetable};
use mtg_cards::value::StatKind;

use super::{Scope, Seen};
use crate::choose::Target;
use crate::zones::Zone;

impl Scope<'_> {
    /// The targets chosen for the specification `index` that its set rule leaves out now: both of a pair that is alike
    /// where they must differ, and all of them where they must be alike or keep to a total. One that has left counts as
    /// it last was (the Run Away Together ruling).
    pub(super) fn ce6_set_broken(&self, index: usize) -> Vec<Target> {
        let (Some(spec), Some(set)) = (self.specs.get(index), self.choices.targets.get(index))
        else {
            return Vec::new();
        };
        let Targetable::Together { rule, .. } = &spec.what else {
            return Vec::new();
        };
        let read = |key: fn(&Seen<'_>) -> Option<i64>| -> Vec<Option<i64>> {
            set.iter()
                .map(|target| self.seen(target.object()?).as_ref().and_then(key))
                .collect()
        };
        let whose = |seen: &Seen<'_>| {
            let player = if seen.zone == Zone::Battlefield {
                seen.controller
            } else {
                seen.owner
            };
            i64::try_from(player.index()).ok()
        };
        let power = |seen: &Seen<'_>| Self::stat(seen, StatKind::Power);
        let within = |values: Vec<Option<i64>>, most| {
            let sum: i64 = values.into_iter().flatten().sum();
            self.amount_of(most, None).is_ok_and(|most| sum <= most)
        };
        match rule {
            TargetSet::DifferentControllers => twins(set, &read(whose)),
            TargetSet::DifferentPowers => twins(set, &read(power)),
            TargetSet::SameController => unlike(set, &read(whose)),
            TargetSet::SameToughness => {
                unlike(set, &read(|seen| Self::stat(seen, StatKind::Toughness)))
            }
            TargetSet::TotalPowerAtMost(most) if !within(read(power), most) => set.clone(),
            TargetSet::TotalManaValueAtMost(most)
                if !within(read(|seen| Self::stat(seen, StatKind::ManaValue)), most) =>
            {
                set.clone()
            }
            _ => Vec::new(),
        }
    }
}

/// The targets whose key another one has.
fn twins(set: &[Target], keys: &[Option<i64>]) -> Vec<Target> {
    let shared = |at: usize| {
        keys[at].is_some()
            && keys
                .iter()
                .enumerate()
                .any(|(other, key)| other != at && *key == keys[at])
    };
    (0..set.len())
        .filter(|at| shared(*at))
        .map(|at| set[at])
        .collect()
}

/// Every target, unless they all have one key.
fn unlike(set: &[Target], keys: &[Option<i64>]) -> Vec<Target> {
    let mut known = keys.iter().flatten();
    let first = known.next();
    if known.all(|key| Some(key) == first) {
        Vec::new()
    } else {
        set.to_vec()
    }
}
