//! Cards worth more on a later turn: put aside for one (foretold, plotted, suspended) or turned into another (cycled)
//! with mana nothing else uses. The evaluation counts a card that leaves the hand as lost, so these are plays by rule
//! and cost no simulation.

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::keyword::Keyword;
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
