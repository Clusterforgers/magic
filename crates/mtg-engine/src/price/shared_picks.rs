//! Several parts of one price that may take the same objects ("Sacrifice a red creature, a green creature, and a white
//! creature"): the player says which object pays which part (CR 118.3, 601.2h), so the parts are payable when any
//! assignment of different objects to them exists, not only the one that serves the first part first.

use std::collections::BTreeMap;

use mtg_core::ids::{ObjectId, PlayerId};

use super::Price;
use crate::parts::{Part, Payer};
use crate::state::GameState;

impl Price {
    /// Objects for each part of the price that takes a fixed number of single objects, the ones of `picked` already given
    /// for the first of its picks, with nothing taken twice; the parts of other kinds have an empty list. `None` when no
    /// assignment serves them all. The `spare` objects are taken last.
    fn assigned(
        &self,
        (state, player, source): (&GameState, PlayerId, ObjectId),
        picked: &[Vec<ObjectId>],
        spare: &[ObjectId],
    ) -> Option<Vec<Vec<ObjectId>>> {
        let mut taken: Vec<Vec<ObjectId>> = vec![Vec::new(); self.parts.len()];
        let mut slots: Vec<(usize, Vec<ObjectId>)> = Vec::new();
        let picks = self
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| matches!(part, Part::Pick(_)))
            .skip(picked.len());
        for (at, part) in picks {
            let Some(count) = part.plain_count() else {
                continue;
            };
            let barred = self.barred(part, source, picked);
            let Part::Pick(pick) = part else { continue };
            let mut found = pick.candidates(&Payer {
                state,
                player,
                source,
                barred: &barred,
                granter: self.granter,
                pays: self.pays,
            });
            found.sort_by_key(|id| spare.contains(id));
            slots.extend(std::iter::repeat_n((at, found), count));
        }
        let mut holder: BTreeMap<ObjectId, usize> = BTreeMap::new();
        for slot in 0..slots.len() {
            if !give(&slots, slot, &mut holder, &mut Vec::new()) {
                return None;
            }
        }
        for (object, slot) in holder {
            if let Some((at, _)) = slots.get(slot)
                && let Some(part) = taken.get_mut(*at)
            {
                part.push(object);
            }
        }
        Some(taken)
    }

    /// What each part would take when serving the parts in order leaves a later one with nothing: the parts that take
    /// single objects share them out, and the others take of what is left.
    pub(super) fn shared_out(
        &self,
        (state, player, source): (&GameState, PlayerId, ObjectId),
        spare: &[ObjectId],
    ) -> Option<Vec<Vec<ObjectId>>> {
        let plain = |part: &&Part| part.plain_count().is_some_and(|count| count > 0);
        if self.parts.iter().filter(plain).count() < 2 {
            return None;
        }
        let mut taken = self.assigned((state, player, source), &[], spare)?;
        for (at, part) in self.parts.iter().enumerate() {
            if part.plain_count().is_some() {
                continue;
            }
            let barred = self.barred(part, source, &taken);
            let found = part.payable(
                &Payer {
                    state,
                    player,
                    source,
                    barred: &barred,
                    granter: self.granter,
                    pays: self.pays,
                },
                spare,
            )?;
            if let Some(part) = taken.get_mut(at) {
                *part = found;
            }
        }
        Some(taken)
    }

    /// Takes out of `candidates` for `part`, the next pick after `picked`, what a later part cannot do without.
    pub(crate) fn keep_for_later(
        &self,
        (state, player, source): (&GameState, PlayerId, ObjectId),
        part: &Part,
        picked: &[Vec<ObjectId>],
        candidates: &mut Vec<ObjectId>,
    ) {
        let later = self
            .parts
            .iter()
            .filter(|part| matches!(part, Part::Pick(_)))
            .skip(picked.len() + 1)
            .any(|part| part.plain_count().is_some_and(|count| count > 0));
        // A part that waits for X is no pick of the price as it is written, so the picks could not be counted off.
        let counted = self.parts.iter().any(Part::is_counted);
        if !later || counted || part.plain_count() != Some(1) {
            return;
        }
        candidates.retain(|candidate| {
            let mut picked = picked.to_vec();
            picked.push(vec![*candidate]);
            self.assigned((state, player, source), &picked, &[])
                .is_some()
        });
    }
}

/// Gives `slot` one of its objects, moving the holder of a taken one to another where that is possible.
fn give(
    slots: &[(usize, Vec<ObjectId>)],
    slot: usize,
    holder: &mut BTreeMap<ObjectId, usize>,
    seen: &mut Vec<ObjectId>,
) -> bool {
    let Some((_, found)) = slots.get(slot) else {
        return false;
    };
    for object in found {
        if seen.contains(object) {
            continue;
        }
        seen.push(*object);
        let free = match holder.get(object).copied() {
            None => true,
            Some(other) => give(slots, other, holder, seen),
        };
        if free {
            holder.insert(*object, slot);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    //! Goal: single objects are shared out among the parts of a price whenever some assignment serves them all, whatever
    //! the order of the parts and of the objects.
    use rstest::rstest;

    use super::*;

    fn served(wanted: &[Vec<u64>]) -> bool {
        let slots: Vec<(usize, Vec<ObjectId>)> = wanted
            .iter()
            .enumerate()
            .map(|(at, found)| (at, found.iter().map(|id| ObjectId(*id)).collect()))
            .collect();
        let mut holder = BTreeMap::new();
        (0..slots.len()).all(|slot| give(&slots, slot, &mut holder, &mut Vec::new()))
            && holder.len() == slots.len()
    }

    #[rstest]
    #[case::each_its_own(&[vec![1], vec![2], vec![3]], true)]
    #[case::the_first_gives_way(&[vec![1, 2], vec![2, 3], vec![1]], true)]
    #[case::a_chain_gives_way(&[vec![1, 2], vec![2, 3], vec![3, 4], vec![1]], true)]
    #[case::one_for_two(&[vec![1], vec![1]], false)]
    #[case::two_for_three(&[vec![1, 2], vec![1, 2], vec![1, 2]], false)]
    #[case::nothing_for_one(&[vec![1, 2], vec![]], false)]
    fn objects_are_shared_out(#[case] wanted: &[Vec<u64>], #[case] expected: bool) {
        assert_eq!(served(wanted), expected);
        let mut turned: Vec<Vec<u64>> = wanted.to_vec();
        turned.reverse();
        assert_eq!(served(&turned), expected);
    }
}
