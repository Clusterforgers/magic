//! Returning a permanent the payer controls to its owner's hand as a cost.

use mtg_cards::refs::{Pred, Ref, Selector};
use mtg_core::ids::ObjectId;

use super::Payer;
use crate::characteristics::controller_of;
use crate::events::{Event, ZoneCause};
use crate::state::GameState;
use crate::zones::Zone;

/// The permanents the payer controls that match.
pub(super) fn candidates(payer: &Payer<'_>, filter: &Selector) -> Vec<ObjectId> {
    payer.matching(
        payer.state.zone(Zone::Battlefield).iter().copied(),
        filter,
        |id| controller_of(payer.state, id) == Some(payer.player),
    )
}

/// The permanents an exile takes: the ones the payer controls that match, and the permanent that gives the ability
/// whoever controls it ("Exile The Dominion Bracelet"), since only a sacrifice needs control (CR 118.3, 701.21a).
pub(super) fn exile_candidates(payer: &Payer<'_>, filter: &Selector) -> Vec<ObjectId> {
    let named = filter.0.contains(&Pred::Is(Ref::Granter));
    payer.matching(
        payer.state.zone(Zone::Battlefield).iter().copied(),
        filter,
        |id| named || controller_of(payer.state, id) == Some(payer.player),
    )
}

/// The permanent goes to its owner's hand.
pub(super) fn event(state: &GameState, object: ObjectId) -> Option<Event> {
    Some(Event::ZoneChanged {
        object,
        from: Zone::Battlefield,
        to: Zone::Hand(state.object(object)?.owner()),
        cause: ZoneCause::Moved,
    })
}

/// "Return a land you control to its owner's hand."
pub(super) fn text(filter: &Selector, count: usize) -> String {
    crate::wording::return_to_hand(filter, count)
}

/// "Exile a creature you control."
pub(super) fn exile_text(filter: &Selector, count: usize) -> String {
    format!(
        "Exile {}.",
        crate::wording::counted(filter, count, "you control")
    )
}
