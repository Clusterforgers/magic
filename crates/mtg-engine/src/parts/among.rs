//! Removing counters in all from among the permanents the payer controls ("Remove three counters from among artifacts
//! you control"). The payer chooses which of them go when more than one choice pays (`choose::held`); a payment that asks no
//! question takes them from the permanents in play order, each as far as it holds the kind.

use mtg_cards::refs::Selector;
use mtg_cards::value::CounterKind;
use mtg_core::ids::{ObjectId, PlayerId};

use super::Payer;
use crate::characteristics::controller_of;
use crate::choose::held::{in_order, taken};
use crate::choose::{CountersOn, Target};
use crate::counters::{CountersChanged, kinds_held};
use crate::events::Event;
use crate::object::GameObject;
use crate::state::GameState;
use crate::zones::Zone;

/// The permanents the payer controls that match.
fn holders(payer: &Payer<'_>, filter: &Selector) -> Vec<ObjectId> {
    payer.matching(
        payer.state.zone(Zone::Battlefield).iter().copied(),
        filter,
        |id| controller_of(payer.state, id) == Some(payer.player),
    )
}

/// The counters of the kind, or of any kind, that the permanents hold, permanent by permanent and kind by kind.
pub(super) fn held_by_all(
    payer: &Payer<'_>,
    filter: &Selector,
    counter: Option<&CounterKind>,
) -> Vec<CountersOn> {
    let mut held = Vec::new();
    for id in holders(payer, filter) {
        let Some(on) = payer.state.object(id).map(GameObject::reference) else {
            continue;
        };
        held.extend(
            kinds_held(payer.state, Target::Object(on))
                .into_iter()
                .filter(|(kind, count)| *count > 0 && counter.is_none_or(|wanted| wanted == kind))
                .map(|(counter, count)| CountersOn {
                    on: id,
                    counter,
                    count,
                }),
        );
    }
    held
}

/// How many counters the permanents hold that the cost may remove.
pub(super) fn most(payer: &Payer<'_>, filter: &Selector, counter: Option<&CounterKind>) -> u32 {
    held_by_all(payer, filter, counter)
        .iter()
        .fold(0u32, |sum, held| sum.saturating_add(held.count))
}

/// Whether the permanents hold at least that many counters.
pub(super) fn payable(
    payer: &Payer<'_>,
    filter: &Selector,
    counter: Option<&CounterKind>,
    count: u32,
) -> bool {
    count == 0 || most(payer, filter, counter) >= count
}

/// "Remove 3 counters from among creatures you control", in the words of a card.
pub(super) fn text(filter: &Selector, counter: Option<&CounterKind>, count: u32) -> String {
    let kind = counter.map(CounterKind::name);
    crate::wording::counters_among(filter, kind, count)
}

/// The counters removed: those the payer chose, or `count` permanent by permanent.
pub(super) fn events(
    state: &GameState,
    (player, source): (PlayerId, ObjectId),
    filter: &Selector,
    counter: Option<&CounterKind>,
    count: u32,
    chosen: Option<&Vec<CountersOn>>,
) -> Vec<Event> {
    let gone = chosen.cloned().unwrap_or_else(|| {
        let held = held_by_all(
            &Payer {
                state,
                player,
                source,
                barred: &[],
                granter: None,
                pays: crate::r4707_pay_costs::PaysFor::Cost,
            },
            filter,
            counter,
        );
        taken(&held, &in_order(&held, count))
    });
    gone.into_iter()
        .filter_map(|line| {
            Some(Event::CountersChanged(CountersChanged {
                on: Target::Object(state.object(line.on)?.reference()),
                counter: line.counter,
                delta: -i32::try_from(line.count).ok()?,
            }))
        })
        .collect()
}
