//! Creatures that block several attackers (CR 509.1a): "can block an additional creature each combat". A blocker is
//! offered with how many attackers it may block beyond the first, the declaration names it once for each attacker it
//! blocks, and its combat damage is divided among those attackers (CR 510.1d).

use std::collections::BTreeMap;

use mtg_core::ids::ObjectId;

use crate::combat::Attacker;
use crate::decision::{BlockOptions, BlockerOption};
use crate::effects::Modification;
use crate::error::IllegalAnswer;
use crate::state::GameState;
use crate::zones::Zone;

/// How many attackers beyond the first the creature `id` may block, as the effects that apply to it say: the sum of every
/// `BlocksAdditional` (each "can block an additional creature" adds one).
pub(crate) fn w14c_extra_blocks(state: &GameState, id: ObjectId) -> usize {
    state
        .object(id)
        .filter(|object| object.zone() == Zone::Battlefield)
        .and_then(|object| state.layers().get(object.id()))
        .map_or(0, |held| {
            held.applied
                .iter()
                .map(|applied| match applied.modification {
                    Modification::BlocksAdditional(count) => count as usize,
                    _ => 0,
                })
                .sum()
        })
}

impl BlockOptions {
    /// Whether `option` could block `attacker` too and give up none of its blocks: it blocks nothing, or fewer attackers
    /// than it may and `attacker` has the blockers it needs with it.
    pub(crate) fn has_room(
        &self,
        option: &BlockerOption,
        attacker: ObjectId,
        blocks: &[(ObjectId, ObjectId)],
    ) -> bool {
        let own = blocks.iter().filter(|(held, _)| *held == option.object);
        let own = own.count();
        let at = blocks.iter().filter(|(_, held)| *held == attacker).count();
        own == 0
            || (own <= option.extra
                && at + 1 >= self.needed_for(attacker)
                && !blocks.contains(&(option.object, attacker)))
    }

    /// The next block a creature owes that must block several attackers, or some named ones, and is declared at fewer of
    /// them: one of those attackers that has the blockers it needs with it and room for it. A creature that blocks nothing
    /// yet is not looked at.
    pub fn clread22_next_block(
        &self,
        blocks: &[(ObjectId, ObjectId)],
    ) -> Option<(ObjectId, ObjectId)> {
        self.blockers.iter().find_map(|option| {
            let of = |held: &&(ObjectId, ObjectId)| held.0 == option.object;
            let wanted = self.required.iter().filter(|id| **id == option.object);
            let owed = option.owed();
            let met = blocks
                .iter()
                .filter(of)
                .filter(|(_, at)| owed.contains(at))
                .count();
            if !blocks.iter().any(|held| of(&held)) || met >= wanted.count().min(option.extra + 1) {
                return None;
            }
            let open = |attacker: &&ObjectId| {
                let held = blocks.iter().filter(|(_, at)| at == *attacker).count();
                !blocks.contains(&(option.object, **attacker))
                    && held < self.limit_for(**attacker)
                    && held + 1 >= self.needed_for(**attacker)
            };
            owed.iter()
                .find(open)
                .map(|attacker| (option.object, *attacker))
        })
    }

    /// `blocks` with every block the creatures that must block several attackers still owe.
    pub(crate) fn clread22_all_blocks(
        &self,
        mut blocks: Vec<(ObjectId, ObjectId)>,
    ) -> Vec<(ObjectId, ObjectId)> {
        while let Some((blocker, attacker)) = self.clread22_next_block(&blocks) {
            let full = |option: &BlockerOption| {
                let held = blocks.iter().filter(|(held, _)| *held == blocker);
                option.object == blocker && held.count() > option.extra
            };
            // A creature that blocks as many as it may, and not those it must, is declared otherwise.
            if self.blockers.iter().any(full) {
                break;
            }
            blocks.push((blocker, attacker));
        }
        blocks
    }
}

/// Checks the pairs of a block declaration: a blocker is named at most once for each attacker and for no more
/// attackers than its options allow.
pub(crate) fn w14c_check_pairs(
    options: &BlockOptions,
    answer: &[(ObjectId, ObjectId)],
) -> Result<(), IllegalAnswer> {
    for (i, (blocker, attacker)) in answer.iter().enumerate() {
        if answer[..i].contains(&(*blocker, *attacker)) {
            return Err(IllegalAnswer::Duplicate("blocker"));
        }
        let allowed = options
            .blockers
            .iter()
            .find(|b| b.object == *blocker)
            .ok_or(IllegalAnswer::NotOffered("blocker"))?;
        if !allowed.can_block.contains(attacker) {
            return Err(IllegalAnswer::NotOffered("attacker to block"));
        }
        let named = answer[..=i].iter().filter(|(b, _)| b == blocker).count();
        if named > 1 + allowed.extra {
            return Err(IllegalAnswer::Duplicate("blocker"));
        }
    }
    Ok(())
}

/// The distinct blockers of a declaration, in the order first named: what a limit on the creatures that block counts.
pub(crate) fn w14c_distinct_blockers(answer: &[(ObjectId, ObjectId)]) -> Vec<ObjectId> {
    let mut blockers = Vec::with_capacity(answer.len());
    for (blocker, _) in answer {
        if !blockers.contains(blocker) {
            blockers.push(*blocker);
        }
    }
    blockers
}

/// The share of combat damage each blocker that blocks several attackers deals to each of them, keyed by (blocker,
/// attacker): lethal damage to each attacker in the order they attack and the rest to the last (CR 510.1d). A blocker
/// that blocks one attacker is left out: it deals all its damage to it.
pub(crate) fn w14c_blocker_shares(
    state: &GameState,
    attackers: &[Attacker],
    power: impl Fn(ObjectId) -> Option<u32>,
) -> BTreeMap<(ObjectId, ObjectId), u32> {
    let mut blocked: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
    for attacker in attackers {
        for blocker in attacker.blockers() {
            blocked.entry(*blocker).or_default().push(attacker.object());
        }
    }
    let mut shares = BTreeMap::new();
    for (blocker, attacked) in blocked.into_iter().filter(|(_, a)| a.len() > 1) {
        let Some(mut left) = power(blocker) else {
            continue;
        };
        // A division its controller's opponent chose for a banding attacker (CR 702.22k).
        if let Some(recorded) = state.combat().blocker_assignment(blocker) {
            for attacker in &attacked {
                let share = recorded
                    .iter()
                    .filter(|(a, _)| a == attacker)
                    .fold(0u32, |sum, (_, n)| sum.saturating_add(*n));
                shares.insert((blocker, *attacker), share);
            }
            continue;
        }
        let deathtouch = crate::keywords::damage_rules(state, blocker).deathtouch;
        for (at, attacker) in attacked.iter().enumerate() {
            let last = at + 1 == attacked.len();
            let lethal = crate::damage::lethal_damage(state, *attacker, deathtouch);
            let share = if last { left } else { left.min(lethal) };
            left -= share;
            shares.insert((blocker, *attacker), share);
        }
    }
    shares
}

#[cfg(test)]
mod tests {
    //! Goal: a creature listed several times as required blocks that many attackers as far as each has room and the blockers it needs, the declaration that leaves one out is refused, and the automatic one is accepted; a creature that must block named attackers may block others beside them, never instead.
    use rstest::rstest;

    use super::*;
    use crate::combat::check_blockers;

    const GUARD: ObjectId = ObjectId(1);
    const BEAR: ObjectId = ObjectId(2);

    /// A Guard that may block three attackers (10, 11 and 12) and must block `listed` of them, and a free Bear.
    fn options(listed: usize, min: &[(u64, usize)], max: &[(u64, usize)]) -> BlockOptions {
        let named = |limits: &[(u64, usize)]| {
            limits
                .iter()
                .map(|(attacker, count)| (ObjectId(*attacker), *count))
                .collect()
        };
        let can_block = vec![ObjectId(10), ObjectId(11), ObjectId(12)];
        BlockOptions {
            blockers: vec![
                BlockerOption {
                    object: GUARD,
                    can_block: can_block.clone(),
                    extra: 2,
                    named: Vec::new(),
                },
                BlockerOption {
                    object: BEAR,
                    can_block,
                    extra: 0,
                    named: Vec::new(),
                },
            ],
            min_blockers: named(min),
            max_blockers: named(max),
            required: vec![GUARD; listed],
            must_be_blocked: Vec::new(),
            must_be_blocked_by: None,
            most: None,
            cant_alone: Vec::new(),
            joins: Vec::new(),
        }
    }

    #[rstest]
    #[case::one_of_one(1, &[], &[], &[(1, 10)], true)]
    #[case::none_of_one(1, &[], &[], &[], false)]
    #[case::two_of_three(3, &[], &[], &[(1, 10), (1, 12)], false)]
    #[case::three_of_three(3, &[], &[], &[(1, 10), (1, 11), (1, 12)], true)]
    #[case::the_third_is_full(3, &[], &[(12, 1)], &[(2, 12), (1, 10), (1, 11)], true)]
    #[case::the_third_has_room(3, &[], &[(12, 2)], &[(2, 12), (1, 10), (1, 11)], false)]
    #[case::a_menacing_third_alone(3, &[(12, 2)], &[], &[(1, 10), (1, 11)], true)]
    #[case::a_menacing_third_with_another(3, &[(12, 3)], &[], &[(1, 10), (1, 11)], true)]
    fn a_creature_blocks_as_many_attackers_as_it_must(
        #[case] listed: usize,
        #[case] min: &[(u64, usize)],
        #[case] max: &[(u64, usize)],
        #[case] blocks: &[(u64, u64)],
        #[case] legal: bool,
    ) {
        let options = options(listed, min, max);
        let blocks: Vec<_> = blocks
            .iter()
            .map(|(blocker, attacker)| (ObjectId(*blocker), ObjectId(*attacker)))
            .collect();
        assert_eq!(check_blockers(&options, &blocks).is_ok(), legal);
        assert_eq!(check_blockers(&options, &options.legal_blocks()), Ok(()));
    }

    /// What a Guard that may block `extra` more attackers and must block the `named` ones may declare.
    #[rstest]
    #[case::the_named_one(1, &[11], &[], &[(1, 11)], true)]
    #[case::beside_another(1, &[11], &[], &[(1, 10), (1, 11)], true)]
    #[case::another_alone(1, &[11], &[], &[(1, 10)], false)]
    #[case::nothing(1, &[11], &[], &[], false)]
    #[case::two_others(1, &[11], &[], &[(1, 10), (1, 12)], false)]
    #[case::both_named(2, &[11, 12], &[], &[(1, 11), (1, 12)], true)]
    #[case::one_of_both_and_another(1, &[11, 12], &[], &[(1, 10), (1, 12)], false)]
    #[case::three_with_both(2, &[11, 12], &[], &[(1, 10), (1, 11), (1, 12)], true)]
    #[case::the_named_one_is_full(1, &[11], &[(11, 1)], &[(2, 11), (1, 10)], true)]
    #[case::the_named_one_has_room(1, &[11], &[(11, 2)], &[(2, 11), (1, 10)], false)]
    fn a_creature_blocks_others_beside_those_named_for_it(
        #[case] extra: usize,
        #[case] named: &[u64],
        #[case] max: &[(u64, usize)],
        #[case] blocks: &[(u64, u64)],
        #[case] legal: bool,
    ) {
        let mut options = options(named.len().min(extra + 1), &[], max);
        options.blockers[0].extra = extra;
        options.blockers[0].named = named.iter().map(|id| ObjectId(*id)).collect();
        let blocks: Vec<_> = blocks
            .iter()
            .map(|(blocker, attacker)| (ObjectId(*blocker), ObjectId(*attacker)))
            .collect();
        assert_eq!(check_blockers(&options, &blocks).is_ok(), legal);
        assert_eq!(check_blockers(&options, &options.legal_blocks()), Ok(()));
    }

    /// An attacker that must be blocked is owed a block by a creature that blocks another and has room for one more.
    #[rstest]
    #[case::room_for_it(1, &[(1, 10)], false)]
    #[case::no_room(0, &[(1, 10)], true)]
    #[case::blocked(1, &[(1, 10), (1, 11)], true)]
    fn a_creature_with_room_serves_an_attacker_that_must_be_blocked(
        #[case] extra: usize,
        #[case] blocks: &[(u64, u64)],
        #[case] legal: bool,
    ) {
        let mut options = options(0, &[], &[]);
        options.blockers.truncate(1);
        options.blockers[0].extra = extra;
        options.must_be_blocked = vec![ObjectId(11)];
        if extra == 0 {
            // Moving the only blocker of an attacker that must be blocked too meets no more.
            options.must_be_blocked.push(ObjectId(10));
        }
        let blocks: Vec<_> = blocks
            .iter()
            .map(|(blocker, attacker)| (ObjectId(*blocker), ObjectId(*attacker)))
            .collect();
        assert_eq!(check_blockers(&options, &blocks).is_ok(), legal);
        assert_eq!(check_blockers(&options, &options.legal_blocks()), Ok(()));
    }
}
