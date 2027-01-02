//! The permanents a mana ability takes as part of its cost (Springleaf Drum taps a creature, Skirk Prospector
//! sacrifices a Goblin) and the choice of which ones a payment takes.
//!
//! A source with such a cost lists, for each part, the permanents it may take (`ManaOption::takes`). A payment is
//! valid when every part gets as many permanents as it takes, no permanent is taken twice and no permanent that another
//! source of the payment uses for its mana is taken; of several uses of one permanent the last may take it. A permanent
//! that only taps for its mana (`makes_first`) may still be sacrificed by another source: the payment uses it first. The
//! engine picks the
//! permanents (`assignment`); [`solving`] finds the payment that is wanted most among those whose sources can all take.

use std::borrow::Cow;

use mtg_core::ids::ObjectId;

use crate::mana::{ManaOption, ManaSource, Payment};
use crate::mana_repeat;
use crate::parts::{Kind, Part};
use crate::spend::Step;
use crate::state::GameState;
use crate::zones::Zone;

/// The most plans [`solving`] tries beyond the first.
const BUDGET: usize = 256;

/// One permanent a part of a cost must take: the owner (an index among the options), the part and what it may take.
struct Slot {
    /// Index of the option the slot belongs to.
    owner: usize,
    /// Index of the part among the option's `takes`.
    part: usize,
    /// The permanents that may fill it.
    from: Vec<ObjectId>,
}

/// The permanents each of `options` takes for each of its parts, or `None` when they cannot all take.
pub(crate) fn assignment(options: &[&ManaOption]) -> Option<Vec<Vec<Vec<ObjectId>>>> {
    let mut slots = Vec::new();
    for (owner, option) in options.iter().enumerate() {
        let source = mana_repeat::real(option.source.object);
        let again = options
            .iter()
            .enumerate()
            .any(|(other, o)| other != owner && mana_repeat::real(o.source.object) == source);
        for (part, take) in option.takes.iter().enumerate() {
            let mut from: Vec<ObjectId> = take
                .from
                .iter()
                .copied()
                .filter(|id| {
                    // The last of several uses of one permanent may take the permanent itself.
                    let own = source == *id;
                    !options.iter().enumerate().any(|(other, o)| {
                        mana_repeat::real(o.source.object) == *id
                            && if own {
                                other > owner
                            } else {
                                other != owner && !(take.sacrifice && makes_first(o))
                            }
                    })
                })
                .collect();
            if take.sacrifice {
                // It takes what makes no mana for this payment first: the maker may be worth keeping.
                from.sort_by_key(|id| {
                    let mut others = options.iter().enumerate().filter(|(at, _)| *at != owner);
                    others.any(|(_, o)| mana_repeat::real(o.source.object) == *id)
                });
            }
            if again {
                // It takes another one first: the permanent is worth more uses later.
                from.sort_by_key(|id| *id == source);
            }
            for _ in 0..take.count {
                slots.push(Slot {
                    owner,
                    part,
                    from: from.clone(),
                });
            }
        }
    }
    // The narrowest slots first fail soonest.
    let mut order: Vec<usize> = (0..slots.len()).collect();
    order.sort_by_key(|&slot| slots[slot].from.len());
    let mut chosen = vec![None; slots.len()];
    if !fill(&order, &slots, &mut chosen) {
        return None;
    }
    let mut taken: Vec<Vec<Vec<ObjectId>>> = options
        .iter()
        .map(|option| vec![Vec::new(); option.takes.len()])
        .collect();
    for (slot, id) in slots.iter().zip(chosen) {
        taken[slot.owner][slot.part].extend(id);
    }
    Some(taken)
}

/// Whether a source only taps itself for its mana, so that the payment uses it before the others and a cost may sacrifice
/// it afterwards, tapped as it is (a Swamp and Lake of the Dead, CR 601.2g, 605.3b).
pub(crate) fn makes_first(option: &ManaOption) -> bool {
    !option.tapless && option.is_free()
}

/// Puts the steps of the sources that only tap themselves before the others when one of `sources` sacrifices something:
/// it may take what has made its mana.
pub(crate) fn makers_first(steps: &mut [Step], sources: &[ManaOption]) {
    let option = |step: &Step| sources.iter().find(|option| option.source == step.source);
    let sacrifices = |option: &ManaOption| option.takes.iter().any(|take| take.sacrifice);
    if steps.iter().filter_map(option).any(sacrifices) {
        steps.sort_by_key(|step| !option(step).is_some_and(makes_first));
    }
}

/// Fills the slots of `order` one after the other with permanents no other slot has.
fn fill(order: &[usize], slots: &[Slot], chosen: &mut Vec<Option<ObjectId>>) -> bool {
    let Some((&slot, rest)) = order.split_first() else {
        return true;
    };
    for &id in &slots[slot].from {
        if chosen.contains(&Some(id)) {
            continue;
        }
        chosen[slot] = Some(id);
        if fill(rest, slots, chosen) {
            return true;
        }
        chosen[slot] = None;
    }
    false
}

/// The options a payment uses: the `held` ones and the sources of `payment`.
fn used<'a>(
    held: &[&'a ManaOption],
    sources: &'a [ManaOption],
    payment: &Payment,
) -> Vec<&'a ManaOption> {
    let mut used = held.to_vec();
    for tap in &payment.taps {
        if used.iter().any(|option| option.source == *tap) {
            continue;
        }
        used.extend(sources.iter().find(|option| option.source == *tap));
    }
    used
}

/// The payment `plan` makes from `sources` when every source of it (and the `held` ones, already chosen) can take what
/// its cost takes; otherwise the most wanted (`better`) of the payments `plan` makes without one of the sources that
/// cannot, searched until none is left or the budget is spent.
///
/// A payment with a source that cannot take has a smallest set of sources that cannot all take; any valid payment
/// leaves one of them out, so every way to leave one out is tried, and the sources that stand in for it (the same
/// permanent with the same parts) with it.
pub(crate) fn solving(
    held: &[&ManaOption],
    sources: &[ManaOption],
    plan: &dyn Fn(&[ManaOption]) -> Option<Payment>,
    better: &dyn Fn(&Payment, &Payment) -> bool,
) -> Option<Payment> {
    if held
        .iter()
        .copied()
        .chain(sources)
        .all(|option| option.takes.is_empty())
    {
        return plan(sources);
    }
    search(held, sources, plan, better, &mut BUDGET.clone())
}

fn search(
    held: &[&ManaOption],
    sources: &[ManaOption],
    plan: &dyn Fn(&[ManaOption]) -> Option<Payment>,
    better: &dyn Fn(&Payment, &Payment) -> bool,
    budget: &mut usize,
) -> Option<Payment> {
    mtg_core::halt::check();
    let payment = plan(sources)?;
    let all = used(held, sources, &payment);
    if assignment(&all).is_some() {
        return Some(payment);
    }
    if *budget == 0 {
        return None;
    }
    *budget -= 1;
    // Drop every source the others can still do without: what is left cannot take, whichever one is removed.
    let mut core = all;
    let mut at = core.len();
    while at > 0 {
        at -= 1;
        let removed = core.remove(at);
        if assignment(&core).is_some() {
            core.insert(at, removed);
        }
    }
    let mut best: Option<Payment> = None;
    for member in core {
        if held.iter().any(|option| option.source == member.source) {
            continue;
        }
        let rest: Vec<ManaOption> = sources
            .iter()
            .filter(|option| {
                !(option.source.object == member.source.object
                    && option.takes == member.takes
                    // An ability that only taps its permanent leaves it to be sacrificed, where the other did not.
                    && makes_first(option) == makes_first(member))
            })
            .cloned()
            .collect();
        if let Some(found) = search(held, &rest, plan, better, budget)
            && best.as_ref().is_none_or(|kept| better(&found, kept))
        {
            best = Some(found);
        }
    }
    best
}

/// Takes `objects` out of `sources`: they make no mana and their costs do not take them, as the cost of an ability or a
/// spell already taps, sacrifices or returns them.
pub(crate) fn leave(sources: &mut Vec<ManaOption>, objects: &[ObjectId]) {
    sources.retain(|option| !objects.contains(&option.source.object));
    for option in sources.iter_mut() {
        for take in &mut option.takes {
            take.from.retain(|id| !objects.contains(id));
        }
    }
}

/// Takes out of `sources` what the `parts` of a cost take, `taken` holding what each of them takes in turn. A permanent
/// the cost sacrifices, returns to a hand or exiles may still be tapped for mana first (CR 601.2g, 601.2h, 602.2b),
/// unless its mana ability itself takes it away; the payment puts the move after the mana.
pub(crate) fn r5506_leave_to_parts<'a>(
    sources: &mut Vec<ManaOption>,
    parts: impl Iterator<Item = &'a Part>,
    taken: &[Vec<ObjectId>],
) {
    let (moved, mut lost) = split_by_leaving(parts, taken);
    lost.extend(moved.iter().copied().filter(|id| {
        sources
            .iter()
            .any(|option| option.source.object == *id && (option.sacrifice || option.exile))
    }));
    leave(sources, &lost);
    r5506_leave_to_other_costs(sources, &[], &moved);
}

/// What the `parts` of a cost take, `taken` holding what each of them takes in turn: the permanents the cost sacrifices,
/// returns or exiles, which may still be tapped for mana or to help pay first (CR 601.2h), then everything else.
pub(crate) fn split_by_leaving<'a>(
    parts: impl Iterator<Item = &'a Part>,
    taken: &[Vec<ObjectId>],
) -> (Vec<ObjectId>, Vec<ObjectId>) {
    let (mut moved, mut lost) = (Vec::new(), Vec::new());
    for (part, objects) in parts.zip(taken) {
        let leaves = match part {
            Part::SacrificeAll(_) => true,
            Part::Pick(pick) => {
                matches!(
                    pick.kind,
                    Kind::Sacrifice | Kind::Return | Kind::ExilePermanent | Kind::Craft
                )
            }
            _ => false,
        };
        if leaves { &mut moved } else { &mut lost }.extend_from_slice(objects);
    }
    (moved, lost)
}

/// Takes out of what the costs of `sources` may take the permanents another cost of the same cast uses: nothing
/// `tapped` by it, and nothing it `moved` (sacrifices, exiles) to sacrifice or exile again. A permanent another cost
/// moves may still be tapped by a mana ability's cost first (CR 601.2g, 601.2h); the payment puts the move after it.
pub(crate) fn r5506_leave_to_other_costs(
    sources: &mut [ManaOption],
    tapped: &[ObjectId],
    moved: &[ObjectId],
) {
    for take in sources
        .iter_mut()
        .flat_map(|option| option.takes.iter_mut())
    {
        let gone: &[ObjectId] = if take.sacrifice || take.exile {
            moved
        } else {
            &[]
        };
        take.from
            .retain(|id| !tapped.contains(id) && !gone.contains(id));
    }
}

/// `sources` without what the `announced` events of the same cast tap or move among what their costs may take
/// ([`r5506_leave_to_other_costs`]).
pub(crate) fn r5506_without_announced(
    sources: &[ManaOption],
    announced: &[crate::events::Event],
) -> Vec<ManaOption> {
    use crate::events::Event;
    let mut tapped = Vec::new();
    let mut moved = Vec::new();
    for event in announced {
        match event {
            Event::PermanentTapped { object } => tapped.push(*object),
            Event::ZoneChanged { object, .. } => moved.push(*object),
            _ => {}
        }
    }
    let mut sources = sources.to_vec();
    r5506_leave_to_other_costs(&mut sources, &tapped, &moved);
    sources
}

/// `sources` without the permanents in `gone` among those their costs may take (they were tapped for convoke).
pub(crate) fn without_taken(
    sources: &[ManaOption],
    gone: &dyn Fn(ObjectId) -> bool,
) -> Vec<ManaOption> {
    sources
        .iter()
        .map(|option| {
            let mut option = option.clone();
            for take in &mut option.takes {
                take.from.retain(|id| !gone(*id));
            }
            option
        })
        .collect()
}

/// `sources` for paying for the card `id`: no cost takes the card from the hand it waits in, and the card is no source
/// of its own mana (a Spirit Guide cast), since it is on the stack (or in exile) by the time the payment is made.
pub(crate) fn for_card<'a>(
    state: &GameState,
    sources: &'a [ManaOption],
    id: ObjectId,
) -> Cow<'a, [ManaOption]> {
    r112_for_card_way(state, sources, id, None)
}

/// [`for_card`] for the card cast the way `way` names, whose rule may narrow the sources of that way only.
pub(crate) fn r112_for_card_way<'a>(
    state: &GameState,
    sources: &'a [ManaOption],
    id: ObjectId,
    way: Option<mtg_cards::value::CastWay>,
) -> Cow<'a, [ManaOption]> {
    if crate::r400_no_mana::r400_no_mana(state, id) {
        return Cow::Owned(Vec::new());
    }
    let in_hand = state
        .object(id)
        .is_some_and(|object| matches!(object.zone(), Zone::Hand(_)));
    let mentioned = |option: &ManaOption| {
        option.source.object == id
            || option
                .takes
                .iter()
                .any(|take| take.exile && take.from.contains(&id))
    };
    if in_hand && sources.iter().any(mentioned) {
        let mut sources = without_taken(sources, &|other| other == id);
        sources.retain(|option| option.source.object != id);
        crate::r4705_spend_from::r4705_sources(state, id, way, &mut sources);
        Cow::Owned(sources)
    } else if crate::r4705_spend_from::r4705_spend_from(state, id, way).is_some() {
        let mut sources = sources.to_vec();
        crate::r4705_spend_from::r4705_sources(state, id, way, &mut sources);
        Cow::Owned(sources)
    } else {
        Cow::Borrowed(sources)
    }
}

/// The sources of `payment` among `sources`, which `assignment` reads.
pub(crate) fn sources_of<'a>(
    sources: &'a [ManaOption],
    taps: &[ManaSource],
) -> Vec<&'a ManaOption> {
    taps.iter()
        .filter_map(|tap| sources.iter().find(|option| option.source == *tap))
        .collect()
}

#[cfg(test)]
mod tests {
    //! Goal: the permanents the sources of a payment take are found when each part gets as many as it takes, none twice and none that another source of the payment uses for its mana unless it only taps for it and is sacrificed after, and a payment whose sources cannot take is planned again without them.
    use mtg_core::mana::ManaType;
    use rstest::rstest;

    use super::*;
    use crate::mana::Take;

    /// A source of the permanent `object` whose parts take `count` of `from` each.
    fn taker(object: u64, takes: &[(u32, &[u64])]) -> ManaOption {
        ManaOption {
            takes: takes
                .iter()
                .map(|(count, from)| Take {
                    sacrifice: false,
                    exile: false,
                    r120_untap: false,
                    count: *count,
                    from: from.iter().map(|id| ObjectId(*id)).collect(),
                })
                .collect(),
            ..ManaOption::new(
                ManaSource {
                    object: ObjectId(object),
                    ability: 0,
                },
                ManaType::Red,
            )
        }
    }

    type Parts<'a> = &'a [(u32, &'a [u64])];

    #[rstest]
    #[case::nothing_to_take(&[(1, &[][..])], true)]
    #[case::one_part_one_permanent(&[(1, &[(1, &[7][..])][..])], true)]
    #[case::the_part_has_none(&[(1, &[(1, &[][..])][..])], false)]
    #[case::two_parts_one_permanent(&[(1, &[(1, &[7][..]), (1, &[7][..])][..])], false)]
    #[case::two_parts_two_permanents(&[(1, &[(1, &[7, 8][..]), (1, &[7][..])][..])], true)]
    #[case::two_sources_one_permanent(&[(1, &[(1, &[7][..])][..]), (2, &[(1, &[7][..])][..])], false)]
    #[case::two_sources_two_permanents(&[(1, &[(1, &[7, 8][..])][..]), (2, &[(1, &[7][..])][..])], true)]
    #[case::a_count_of_two(&[(1, &[(2, &[7, 8][..])][..])], true)]
    #[case::a_count_of_two_with_one_permanent(&[(1, &[(2, &[7][..])][..])], false)]
    #[case::the_other_source_makes_its_mana(&[(1, &[(1, &[2][..])][..]), (2, &[][..])], false)]
    #[case::the_last_use_may_take_its_source(&[(1, &[(1, &[1, 7][..])][..]), (1, &[(1, &[1, 7][..])][..])], true)]
    #[case::an_earlier_use_may_not(&[(1, &[(1, &[1][..])][..]), (1, &[(1, &[7][..])][..])], false)]
    #[case::the_source_may_take_itself(&[(1, &[(1, &[1][..])][..]), (2, &[][..])], true)]
    fn permanents_are_taken_once_and_never_from_another_source(
        #[case] sources: &[(u64, Parts<'_>)],
        #[case] taken: bool,
    ) {
        let options: Vec<ManaOption> = sources
            .iter()
            .map(|(object, takes)| taker(*object, takes))
            .collect();
        let found = assignment(&options.iter().collect::<Vec<_>>());
        assert_eq!(found.is_some(), taken);
        if let Some(found) = found {
            let mut all: Vec<ObjectId> = found.concat().concat();
            let total = all.len();
            all.sort();
            all.dedup();
            assert_eq!(all.len(), total, "no permanent twice");
        }
    }

    #[rstest]
    #[case::a_land_that_makes_mana_first(true, false, true)]
    #[case::one_that_is_tapped_twice(false, false, false)]
    #[case::one_that_its_own_mana_sacrifices(true, true, false)]
    fn a_permanent_that_only_taps_for_mana_may_be_sacrificed_after(
        #[case] sacrificed: bool,
        #[case] itself: bool,
        #[case] taken: bool,
    ) {
        let mut lake = taker(1, &[(1, &[2])]);
        lake.takes[0].sacrifice = sacrificed;
        let mut swamp = taker(2, &[]);
        swamp.sacrifice = itself;
        assert_eq!(assignment(&[&lake, &swamp]).is_some(), taken);
        // The payment uses it first, wherever it stands.
        let step = |option: &ManaOption| Step {
            source: option.source,
            paid: Vec::new(),
            restricted: Vec::new(),
        };
        let mut steps = [step(&lake), step(&swamp)];
        makers_first(&mut steps, &[lake.clone(), swamp.clone()]);
        assert_eq!(steps[0].source == swamp.source, taken);
    }

    #[test]
    fn a_plan_that_cannot_take_is_made_again_without_the_source_that_cannot() {
        let (drum, other, plain) = (
            taker(1, &[(1, &[9])]),
            taker(2, &[(1, &[9])]),
            taker(3, &[]),
        );
        // A plan that uses every source it is given.
        let planner = |chosen: &[ManaOption]| {
            Some(Payment {
                taps: chosen.iter().map(|option| option.source).collect(),
                ..Payment::default()
            })
        };
        let better = |a: &Payment, b: &Payment| a.taps.len() > b.taps.len();
        let found = solving(&[], &[drum, other, plain.clone()], &planner, &better).unwrap();
        assert_eq!(
            found.taps.len(),
            2,
            "one of the two that share a permanent is left out"
        );
        assert!(found.taps.contains(&plain.source));
        let found = solving(&[], std::slice::from_ref(&plain), &planner, &better).unwrap();
        assert_eq!(found.taps, [plain.source]);
    }
}
