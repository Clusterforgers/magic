//! Goal: the automatic answer to an offer of attackers or blockers is always one the check accepts, and some declaration
//! always is, whatever mix of creatures that must or can't act alone, attackers that must be blocked by one, two or a
//! creature of a kind, limits on the declaration and on the blockers of each attacker, and menace the offer holds; a
//! requirement is obeyed only as far as the restrictions and the other requirements let it.
use mtg_core::ids::{ObjectId, PlayerId};
use proptest::prelude::*;
use rstest::rstest;

use crate::combat::{AttackTarget, check_attackers, check_blockers};
use crate::decision::{AttackOptions, AttackerOption, BlockOptions, BlockerOption};
use crate::error::IllegalAnswer;
use crate::legal_declaration::search;

const FOE: AttackTarget = AttackTarget::Player(PlayerId(1));

fn id(raw: u64) -> ObjectId {
    ObjectId(raw)
}

/// The rules on one attacker of an offer: how many creatures must block it if able (none, one, or two for "two or
/// more"), whether it has menace, the most creatures that may block it together, and which blockers (by index) are of
/// the kind one of which must block it if able.
#[derive(Debug, Clone, Default)]
struct AttackerRules {
    owed: usize,
    menace: bool,
    limit: Option<usize>,
    kind: Option<Vec<bool>>,
}

/// Rules from the flags of the first proptest: must be blocked by one and menace.
fn plain_rules(owed: &[bool], menace: &[bool]) -> Vec<AttackerRules> {
    owed.iter()
        .zip(menace)
        .map(|(owed, menace)| AttackerRules {
            owed: usize::from(*owed),
            menace: *menace,
            ..AttackerRules::default()
        })
        .collect()
}

/// An offer built the way the engine builds it: a creature that can't act alone is never required, the attackers that
/// must be blocked, need two blockers or are limited are offered ones, and an attacker that needs more blockers than
/// it may have is offered to none.
fn block_offer(
    can: &[Vec<bool>],
    flags: &[(bool, bool)],
    rules: &[AttackerRules],
    most: Option<usize>,
) -> BlockOptions {
    let attackers = rules.len();
    let blockable = |a: usize| !(rules[a].menace && rules[a].limit == Some(1));
    let rows: Vec<(BlockerOption, (bool, bool))> = can
        .iter()
        .zip(flags)
        .enumerate()
        .map(|(i, (row, flag))| {
            let option = BlockerOption {
                object: id(i as u64 + 1),
                can_block: (0..attackers)
                    .filter(|a| row[*a] && blockable(*a))
                    .map(|a| id(100 + a as u64))
                    .collect(),
                extra: 0,
                named: Vec::new(),
            };
            (option, *flag)
        })
        .filter(|(option, _)| !option.can_block.is_empty())
        .collect();
    let offered = |attacker: ObjectId| rows.iter().any(|(b, _)| b.can_block.contains(&attacker));
    let cant_alone: Vec<ObjectId> = rows
        .iter()
        .filter(|(_, (alone, _))| *alone)
        .map(|(b, _)| b.object)
        .collect();
    let required = rows
        .iter()
        .filter(|(b, (_, req))| *req && !cant_alone.contains(&b.object))
        .map(|(b, _)| b.object)
        .collect();
    let named: Vec<(ObjectId, &AttackerRules)> = rules
        .iter()
        .enumerate()
        .map(|(a, rules)| (id(100 + a as u64), rules))
        .filter(|(attacker, _)| offered(*attacker))
        .collect();
    let by_kind: Vec<(ObjectId, Vec<ObjectId>)> = named
        .iter()
        .filter_map(|(attacker, rules)| {
            let mask = rules.kind.as_ref()?;
            let able: Vec<ObjectId> = rows
                .iter()
                .filter(|(b, _)| b.can_block.contains(attacker))
                .map(|(b, _)| b.object)
                .filter(|b| {
                    usize::try_from(b.0 - 1)
                        .ok()
                        .and_then(|at| mask.get(at))
                        .copied()
                        .unwrap_or(false)
                })
                .collect();
            (!able.is_empty()).then_some((*attacker, able))
        })
        .collect();
    BlockOptions {
        must_be_blocked: named
            .iter()
            .flat_map(|(attacker, rules)| std::iter::repeat_n(*attacker, rules.owed))
            .collect(),
        must_be_blocked_by: (!by_kind.is_empty()).then(|| Box::new(by_kind)),
        min_blockers: named
            .iter()
            .filter(|(attacker, rules)| {
                // The offer drops an attacker that fewer creatures than it needs could block together.
                rules.menace
                    && most.is_none_or(|most| most >= 2)
                    && rows
                        .iter()
                        .filter(|(b, _)| b.can_block.contains(attacker))
                        .count()
                        >= 2
            })
            .map(|(attacker, _)| (*attacker, 2))
            .collect(),
        max_blockers: named
            .iter()
            .filter_map(|(attacker, rules)| Some((*attacker, rules.limit?)))
            .collect(),
        required,
        most,
        cant_alone,
        joins: Vec::new(),
        blockers: rows.into_iter().map(|(b, _)| b).collect(),
    }
}

/// Whether any declaration of at most one block per blocker is accepted.
fn some_declaration_is_accepted(options: &BlockOptions) -> bool {
    let slots: Vec<Vec<(ObjectId, ObjectId)>> = options
        .blockers
        .iter()
        .map(|b| b.can_block.iter().map(|a| (b.object, *a)).collect())
        .collect();
    let mut budget = usize::MAX;
    search(&slots, &|blocks| options.accepts(blocks), &mut budget).is_some()
}

proptest! {
    #[test]
    fn the_automatic_blocks_are_always_accepted(
        can in prop::collection::vec(prop::collection::vec(any::<bool>(), 4), 1..6),
        flags in prop::collection::vec((any::<bool>(), any::<bool>()), 6),
        must in prop::collection::vec(any::<bool>(), 4),
        menace in prop::collection::vec(prop::bool::weighted(0.2), 4),
        most in prop::option::of(1usize..4),
    ) {
        let options = block_offer(&can, &flags, &plain_rules(&must, &menace), most);
        prop_assert!(some_declaration_is_accepted(&options), "{:?}", options);
        let blocks = options.legal_blocks();
        prop_assert_eq!(check_blockers(&options, &blocks), Ok(()), "{:?} {:?}", options, blocks);
    }

    /// Requirements are obeyed only as far as the limits on each attacker's blockers allow (CR 509.1c): "must be
    /// blocked by two or more creatures if able" beside "can't be blocked by more than one creature" (Gorm the Great
    /// with Familiar Ground), "must be blocked by an Eldrazi if able" on an attacker one creature fills.
    #[test]
    fn the_automatic_blocks_are_accepted_under_limits_on_blockers(
        can in prop::collection::vec(prop::collection::vec(any::<bool>(), 4), 1..6),
        flags in prop::collection::vec((prop::bool::weighted(0.2), prop::bool::weighted(0.3)), 6),
        rules in prop::collection::vec(
            (
                0usize..3,
                prop::bool::weighted(0.2),
                prop::option::weighted(0.4, 1usize..3),
                prop::option::weighted(0.3, prop::collection::vec(any::<bool>(), 6)),
            )
                .prop_map(|(owed, menace, limit, kind)| AttackerRules { owed, menace, limit, kind }),
            4,
        ),
        most in prop::option::weighted(0.3, 1usize..4),
    ) {
        let options = block_offer(&can, &flags, &rules, most);
        prop_assert!(some_declaration_is_accepted(&options), "{:?}", options);
        let blocks = options.legal_blocks();
        prop_assert_eq!(check_blockers(&options, &blocks), Ok(()), "{:?} {:?}", options, blocks);
    }

    #[test]
    fn the_automatic_attack_is_always_accepted(
        flags in prop::collection::vec((any::<bool>(), any::<bool>()), 1..7),
        most in prop::option::of(1usize..4),
    ) {
        let attackers: Vec<AttackerOption> = (0..flags.len())
            .map(|i| AttackerOption::free(id(i as u64 + 1), vec![FOE]))
            .collect();
        let cant_alone: Vec<ObjectId> = attackers
            .iter()
            .zip(&flags)
            .filter(|(_, (alone, _))| *alone)
            .map(|(a, _)| a.object)
            .collect();
        let required = attackers
            .iter()
            .zip(&flags)
            .filter(|(a, (_, req))| *req && !cant_alone.contains(&a.object))
            .map(|(a, _)| a.object)
            .collect();
        let options = AttackOptions {
            attackers,
            required,
            mana: 0,
            most,
            most_at: Vec::new(),
            cant_alone,
            joins: Vec::new(),
            at_least_one: None,
            party: None,
        };
        let attack = options.legal_attack();
        prop_assert_eq!(check_attackers(&options, &attack), Ok(()), "{:?} {:?}", options, attack);
    }
}

#[test]
fn an_attacker_that_must_be_blocked_brings_a_second_blocker_to_one_that_cant_block_alone() {
    let blocker = |object, can| BlockerOption {
        object: id(object),
        can_block: vec![id(can)],
        extra: 0,
        named: Vec::new(),
    };
    let options = BlockOptions {
        blockers: vec![blocker(1, 100), blocker(2, 100)],
        min_blockers: Vec::new(),
        max_blockers: Vec::new(),
        required: Vec::new(),
        must_be_blocked: vec![id(100)],
        must_be_blocked_by: None,
        most: None,
        cant_alone: vec![id(1)],
        joins: Vec::new(),
    };
    let blocks = options.legal_blocks();
    assert!(options.accepts(&blocks) && !blocks.is_empty(), "{blocks:?}");
}

fn ids(raw: &[u64]) -> Vec<ObjectId> {
    raw.iter().copied().map(id).collect()
}

/// An offer of blockers, each with the attackers it can block, and no rule beyond that.
fn offer(rows: &[(u64, &[u64])]) -> BlockOptions {
    BlockOptions {
        blockers: rows
            .iter()
            .map(|(object, can)| BlockerOption {
                object: id(*object),
                can_block: ids(can),
                extra: 0,
                named: Vec::new(),
            })
            .collect(),
        min_blockers: Vec::new(),
        max_blockers: Vec::new(),
        required: Vec::new(),
        must_be_blocked: Vec::new(),
        must_be_blocked_by: None,
        most: None,
        cant_alone: Vec::new(),
        joins: Vec::new(),
    }
}

/// Gorm the Great (100) must be blocked, and by two or more creatures if able; creatures 1 to 3 can block it, at most
/// `limit` together.
fn gorm(limit: Option<usize>) -> BlockOptions {
    BlockOptions {
        must_be_blocked: ids(&[100, 100]),
        max_blockers: limit.map(|most| (id(100), most)).into_iter().collect(),
        ..offer(&[(1, &[100]), (2, &[100]), (3, &[100])])
    }
}

/// Two attackers (100, 101) that must each be blocked by two or more creatures if able; creature 3 can block either.
fn two_gorms() -> BlockOptions {
    BlockOptions {
        must_be_blocked: ids(&[100, 100, 101, 101]),
        ..offer(&[(1, &[101]), (2, &[100]), (3, &[100, 101])])
    }
}

/// An attacker (100) that must be blocked by a creature of a kind (5) if able and can't be blocked by more than one
/// creature; creature 1, of another kind, can block it too and must block when `bound`.
fn by_kind_limited(bound: bool) -> BlockOptions {
    BlockOptions {
        max_blockers: vec![(id(100), 1)],
        must_be_blocked_by: Some(Box::new(vec![(id(100), ids(&[5]))])),
        required: if bound { ids(&[1]) } else { Vec::new() },
        ..offer(&[(1, &[100]), (5, &[100])])
    }
}

/// Two attackers (100, 101) that must each be blocked by the one creature of the kind (5), which can block either;
/// creatures 1 and 2 must block.
fn one_of_kind_for_two() -> BlockOptions {
    BlockOptions {
        required: ids(&[1, 2]),
        must_be_blocked_by: Some(Box::new(vec![(id(100), ids(&[5])), (id(101), ids(&[5]))])),
        ..offer(&[(1, &[101]), (2, &[100]), (5, &[100, 101])])
    }
}

/// An attacker (100) that must be blocked if able and can't be blocked by more than one creature, which only creatures
/// that can't block alone (1, 2) could block.
fn alone_pair_limited() -> BlockOptions {
    BlockOptions {
        max_blockers: vec![(id(100), 1)],
        must_be_blocked: ids(&[100]),
        cant_alone: ids(&[1, 2]),
        ..offer(&[(1, &[100]), (2, &[100])])
    }
}

/// An attacker (100) that must be blocked if able, which only creature 1 can block; creature 1 can block attacker 101
/// too, which no rule names.
fn must_or_free() -> BlockOptions {
    BlockOptions {
        must_be_blocked: ids(&[100]),
        ..offer(&[(1, &[100, 101])])
    }
}

const SHORT: IllegalAnswer = IllegalAnswer::Required("blocked attacker");

/// A requirement is obeyed only as far as the restrictions and the other requirements let it (CR 509.1c): a declaration
/// that could obey one more requirement only by giving up another stands, and the automatic declaration is accepted.
#[rstest]
#[case::gorm_unblocked_under_a_limit(gorm(Some(1)), &[], Err(SHORT))]
#[case::gorm_by_one_under_a_limit(gorm(Some(1)), &[(1, 100)], Ok(()))]
#[case::gorm_by_two_under_a_limit(gorm(Some(1)), &[(1, 100), (2, 100)], Err(IllegalAnswer::TooManyBlockers { allowed: 1, got: 2 }))]
#[case::gorm_by_one(gorm(None), &[(1, 100)], Err(SHORT))]
#[case::gorm_by_two(gorm(None), &[(1, 100), (2, 100)], Ok(()))]
#[case::gorm_by_one_under_a_limit_of_two(gorm(Some(2)), &[(1, 100)], Err(SHORT))]
#[case::gorm_by_two_under_a_limit_of_two(gorm(Some(2)), &[(1, 100), (2, 100)], Ok(()))]
#[case::two_gorms_the_first_gets_the_shared_creature(two_gorms(), &[(2, 100), (3, 100), (1, 101)], Ok(()))]
#[case::two_gorms_the_second_gets_the_shared_creature(two_gorms(), &[(2, 100), (1, 101), (3, 101)], Ok(()))]
#[case::two_gorms_left_short(two_gorms(), &[(2, 100), (1, 101)], Err(SHORT))]
#[case::a_free_blocker_fills_the_block_the_kind_could(by_kind_limited(false), &[(1, 100)], Err(SHORT))]
#[case::the_kind_fills_the_block(by_kind_limited(false), &[(5, 100)], Ok(()))]
#[case::the_kind_beside_another_over_the_limit(by_kind_limited(false), &[(1, 100), (5, 100)], Err(IllegalAnswer::TooManyBlockers { allowed: 1, got: 2 }))]
#[case::a_bound_blocker_fills_the_block(by_kind_limited(true), &[(1, 100)], Ok(()))]
#[case::the_kind_in_place_of_a_bound_blocker(by_kind_limited(true), &[(5, 100)], Ok(()))]
#[case::the_kind_blocks_the_first(one_of_kind_for_two(), &[(1, 101), (2, 100), (5, 100)], Ok(()))]
#[case::the_kind_blocks_the_second(one_of_kind_for_two(), &[(1, 101), (2, 100), (5, 101)], Ok(()))]
#[case::the_kind_blocks_neither(one_of_kind_for_two(), &[(1, 101), (2, 100)], Err(SHORT))]
#[case::the_only_blocker_kept_on_a_free_attacker(must_or_free(), &[(1, 101)], Err(SHORT))]
#[case::the_only_blocker_on_the_attacker_that_must_be_blocked(must_or_free(), &[(1, 100)], Ok(()))]
#[case::a_pair_that_cant_block_alone_stays_back(alone_pair_limited(), &[], Ok(()))]
#[case::one_of_the_pair_alone(alone_pair_limited(), &[(1, 100)], Err(IllegalAnswer::NotAlone("blocker")))]
fn requirements_give_way_to_restrictions_and_to_each_other(
    #[case] options: BlockOptions,
    #[case] blocks: &[(u64, u64)],
    #[case] expected: Result<(), IllegalAnswer>,
) {
    let blocks: Vec<(ObjectId, ObjectId)> = blocks.iter().map(|(b, a)| (id(*b), id(*a))).collect();
    assert_eq!(check_blockers(&options, &blocks), expected);
    let automatic = options.legal_blocks();
    assert_eq!(
        check_blockers(&options, &automatic),
        Ok(()),
        "{automatic:?}"
    );
}
