//! Cards worth more on a later turn: put aside for one (foretold, plotted, suspended) or turned into another (cycled)
//! with mana nothing else uses. The evaluation counts a card that leaves the hand as lost, so these are plays by rule
//! and cost no simulation.

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::keyword::Keyword;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::ability_reader;
use mtg_engine::decision::{PriorityAction, PriorityOptions};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;

use super::knobs::{Rule, follows};
use super::needs::Needs;
use super::priority::{Window, window};
use super::rules;
use super::seen::Seen;
use super::threat;

/// What foretelling a card costs unless something makes it cheaper.
const FORETELL: u32 = 2;

/// Turns a suspended card may arrive later than its mana would cast it: it comes for less, and the mana of that turn is
/// free for another.
const LATER: u32 = 2;

/// What the seat does with the mana it has left as it is about to end its second main phase: a card put aside, else a
/// card worth less than an unseen one cycled; none while the mana answers something better.
pub(super) fn left_over(seen: &Seen<'_>, options: &PriorityOptions) -> Option<PriorityAction> {
    if window(seen) != Window::Main || seen.turn().step() != Step::Main2 {
        return None;
    }
    let open = threat::open_mana(seen, &seen.bodies());
    // An answer in hand keeps its mana.
    let free = |id: ObjectId, cost: u32| {
        !threat::fast_interaction(seen, Some(id))
            .iter()
            .any(|(needed, _)| *needed <= open && *needed > open.saturating_sub(cost))
    };
    if follows(Rule::Aside)
        && let Some(play) = put_aside(seen, options, &free)
    {
        return Some(play);
    }
    if !follows(Rule::Cycles) {
        return None;
    }
    let spares = Needs::of(seen).spares(seen, seen.own_hand());
    spares.into_iter().find_map(|id| {
        let mut offered = options
            .abilities
            .iter()
            .filter(|ability| ability.object == id);
        offered
            .find(|ability| {
                ability_reader::ability(seen.state(), **ability).is_some_and(|rule| {
                    seen.zone(id) == Some(Zone::Hand(seen.seat()))
                        && turns_over(&rule)
                        && free(id, rules::mana(&rule))
                })
            })
            .map(|ability| PriorityAction::Activate(*ability))
    })
}

/// Whether `rule` discards its own card for another and asks for mana alone beside it.
pub(super) fn turns_over(rule: &Ability) -> bool {
    let cheap = |item: &CostItem| matches!(item, CostItem::Mana(_) | CostItem::DiscardSelf);
    rules::any(rule.effects(), &rules::draws) && rules::costs(rule).iter().all(cheap)
}

/// The card of the hand to put aside: one out of reach this turn, the dearest first.
fn put_aside(
    seen: &Seen<'_>,
    options: &PriorityOptions,
    free: &dyn Fn(ObjectId, u32) -> bool,
) -> Option<PriorityAction> {
    let reach = u32::try_from(Needs::of(seen).out).unwrap_or(u32::MAX);
    let late = |id: &&ObjectId| !options.castable.contains(id);
    let suspended = options.suspendable.iter().filter(late).filter_map(|id| {
        let card = seen.card(*id)?;
        let (time, cost) = keyword(card, |word| match word {
            Keyword::Suspend { time, cost } if *time > 0 => Some((*time, mana(cost))),
            _ => None,
        })?;
        // A card without a mana cost is cast no other way.
        let wait = card
            .mana_cost
            .as_ref()
            .map(|_| seen.mana_value(*id).saturating_sub(reach));
        let worth = wait.is_none_or(|wait| time <= wait + LATER);
        (worth && free(*id, cost)).then_some((*id, PriorityAction::Suspend(*id)))
    });
    let foretold = options.foretellable.iter().filter(late);
    let foretold = foretold
        .filter(|id| free(**id, FORETELL))
        .map(|id| (*id, PriorityAction::Foretell(*id)));
    let plotted = options.plottable.iter().filter(late).filter_map(|id| {
        let cost = keyword(seen.card(*id)?, |word| match word {
            Keyword::Plot(cost) => Some(mana(cost)),
            _ => None,
        })?;
        free(*id, cost).then_some((*id, PriorityAction::Plot(*id)))
    });
    suspended
        .chain(foretold)
        .chain(plotted)
        .max_by_key(|(id, _)| (seen.mana_value(*id), std::cmp::Reverse(*id)))
        .map(|(_, play)| play)
}

/// What `look` reads off the first keyword of `card` it answers for.
fn keyword<T>(card: &CardDefinition, look: impl Fn(&Keyword) -> Option<T>) -> Option<T> {
    card.rules.iter().find_map(|rule| match rule.as_ref() {
        Ability::Keyword(word) => look(word),
        _ => None,
    })
}

/// The mana `cost` asks for.
fn mana(cost: &Cost) -> u32 {
    let of = |item: &CostItem| match item {
        CostItem::Mana(cost) => cost.rest().mana_value(),
        _ => 0,
    };
    cost.0.iter().map(of).sum()
}

/// A spell the seat can pay for now and what it gains over keeping it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Gain {
    /// The card.
    pub id: ObjectId,
    /// Its mana value.
    pub cost: u32,
    /// What casting it alone gains over a pass.
    pub gain: f64,
    /// Whether it is a permanent that needs nothing of the others.
    pub permanent: bool,
}

/// How much better than the best single spell, and what still fits beside it, a set has to be.
const BETTER: f64 = 0.5;

/// Spells a set is chosen from, the ones that gain most.
const WEIGHED: usize = 8;

/// The spells of `gains` that together gain most for `open` mana, the one that gains most first, when they beat every set
/// that holds `best`; at most one of them is no permanent, since two answers may be for one threat.
pub(super) fn better_set(gains: &[Gain], best: ObjectId, open: u32) -> Option<Vec<Gain>> {
    let mut sorted = gains.to_vec();
    sorted.sort_by(|a, b| b.gain.total_cmp(&a.gain));
    sorted.truncate(WEIGHED);
    let (mut with_best, mut others) = (0.0, (0.0, 0_u32));
    for set in 1_u32..1 << sorted.len() {
        let held = || {
            let each = sorted.iter().enumerate();
            each.filter(move |(at, _)| set & (1 << at) != 0)
                .map(|(_, gain)| gain)
        };
        if held().map(|gain| gain.cost).sum::<u32>() > open
            || held().filter(|gain| !gain.permanent).count() > 1
        {
            continue;
        }
        let worth: f64 = held().map(|gain| gain.gain).sum();
        if held().any(|gain| gain.id == best) {
            with_best = f64::max(with_best, worth);
        } else if worth > others.0 {
            others = (worth, set);
        }
    }
    (others.0 > with_best + BETTER).then(|| {
        let each = sorted.iter().enumerate();
        each.filter(|(at, _)| others.1 & (1 << at) != 0)
            .map(|(_, gain)| *gain)
            .collect()
    })
}

/// Whether the card `id` is a permanent that can be weighed beside others: no answer to one threat, no Aura on one host.
pub(super) fn stands_alone(seen: &Seen<'_>, id: ObjectId) -> bool {
    seen.card(id).is_some_and(|card| {
        let read = threat::traits(card);
        read.permanent && !read.removal && !card.subtypes.iter().any(|kind| kind.0 == "Aura")
            || card.types.contains(&CardType::Creature) && !read.removal
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a set of spells is cast in place of the best one only when it gains more for the mana there is, never
    //! with two answers in it, and with the spell that gains most first.
    use rstest::rstest;

    use super::*;

    fn gain(at: u32, cost: u32, gain: f64, permanent: bool) -> Gain {
        Gain {
            id: ObjectId(at),
            cost,
            gain,
            permanent,
        }
    }

    #[rstest]
    #[case::two_for_all_the_mana(&[(5, 9.0, true), (3, 7.0, true), (3, 6.0, true)], 6, Some(&[2, 3]))]
    #[case::the_one_leaves_room(&[(5, 9.0, true), (3, 7.0, true), (3, 6.0, true)], 8, None)]
    #[case::too_little_mana(&[(5, 9.0, true), (3, 7.0, true), (3, 6.0, true)], 5, None)]
    #[case::one_great_spell(&[(6, 20.0, true), (3, 7.0, true), (3, 6.0, true)], 6, None)]
    #[case::two_answers(&[(5, 9.0, true), (3, 7.0, false), (3, 6.0, false)], 6, None)]
    #[case::an_answer_and_a_body(&[(5, 9.0, true), (3, 6.0, false), (3, 7.0, true)], 6, Some(&[3, 2]))]
    #[case::three_small_ones(&[(6, 9.0, true), (2, 4.0, true), (2, 4.5, true), (2, 5.0, true)], 6, Some(&[4, 3, 2]))]
    #[case::hardly_better(&[(5, 9.0, true), (3, 4.8, true), (3, 4.6, true)], 6, None)]
    fn sets_beat_the_best_spell_only_when_they_gain_more(
        #[case] spells: &[(u32, f64, bool)],
        #[case] open: u32,
        #[case] chosen: Option<&[u32]>,
    ) {
        let gains: Vec<Gain> = (1..)
            .zip(spells)
            .map(|(at, (cost, worth, permanent))| gain(at, *cost, *worth, *permanent))
            .collect();
        let found = better_set(&gains, ObjectId(1), open)
            .map(|set| set.iter().map(|gain| gain.id.0).collect::<Vec<_>>());
        assert_eq!(found.as_deref(), chosen);
    }
}
