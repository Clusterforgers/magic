//! Draws of one batch are sequential (CR 121.6, 614.6): each draw, kept or replaced, sees the libraries as the events
//! before it leave them, so a draw kept after a replaced one ("reveal until", dredge) takes the card on top then, and a
//! replacement of a later draw reveals below the cards the earlier draws took; what a replacement of a later draw does
//! sees the cards the earlier replacements moved, so "instead, each opponent discards a card" twice takes two cards.

use mtg_core::ids::{ObjectId, PlayerId};

use super::{Item, Pass};
use crate::events::Event;
use crate::state::GameState;
use crate::zones::Zone;

impl Pass<'_> {
    /// The state as the events of the slots before `at` leave the libraries, or none when they touch no library.
    pub(super) fn lg1_libraries_before(&self, at: usize) -> Option<GameState> {
        self.lg1_folded_before(at, touches_library)
    }

    /// The state as the events of the slots before `at` leave the libraries and the cards they move, or none when
    /// there are no such events: the effects that replace the draw at `at` happen after the draws and replacements
    /// before it (CR 121.6).
    pub(super) fn lg1_before_draw(&self, at: usize) -> Option<GameState> {
        self.lg1_folded_before(at, |event| touches_library(event) || moves_card(event))
    }

    /// The state with the events of the slots before `at` that `keep` names applied, or none when it names none.
    fn lg1_folded_before(&self, at: usize, keep: fn(&Event) -> bool) -> Option<GameState> {
        let events: Vec<&Event> = self.slots[..at]
            .iter()
            .filter_map(|slot| match &slot.item {
                Item::One(event) if keep(event) => Some(event),
                _ => None,
            })
            .collect();
        if events.is_empty() {
            return None;
        }
        let mut state = self.state.clone();
        for event in events {
            lg1_step(&mut state, event);
        }
        Some(state)
    }

    /// The library of `player` as the events before `at` leave it, top first.
    pub(super) fn lg1_library_at(&self, at: usize, player: PlayerId) -> Vec<ObjectId> {
        let state = self.lg1_libraries_before(at);
        state
            .as_ref()
            .unwrap_or(self.state)
            .zone(Zone::Library(player))
            .iter()
            .rev()
            .copied()
            .collect()
    }
}

/// Names the top card in each draw as the events before it leave the library, in order, and drops the discard of a card
/// that is not in the hand by then: when a replacement of a draw ("instead draw it, reveal it ... discard it") has its
/// draw replaced in turn ("instead reveal it ... put it into the graveyard"), the card never reaches the hand, and only a
/// card in the hand can be discarded (CR 701.9a).
pub(super) fn lg1_sequential_draws(state: &GameState, events: &mut Vec<Event>) {
    let mut state = state.clone();
    events.retain_mut(|event| {
        if let Event::CardDiscarded { player, object } = event
            && !state.zone(Zone::Hand(*player)).contains(object)
        {
            return false;
        }
        if touches_library(event) || moves_card(event) {
            *event = lg1_step(&mut state, event);
        }
        true
    });
}

/// Applies a library event to `state`; a draw takes the card on top now. The event as applied.
fn lg1_step(state: &mut GameState, event: &Event) -> Event {
    let event = match event {
        Event::CardDrawn { player, .. } | Event::DrewFromEmptyLibrary { player } => {
            match state.zone(Zone::Library(*player)).last() {
                Some(&object) => Event::CardDrawn {
                    player: *player,
                    object,
                },
                None => Event::DrewFromEmptyLibrary { player: *player },
            }
        }
        // A shuffle a replacement left without its order is made here: a draw after it takes from the new order.
        Event::LibraryShuffled { player, order } if order.is_empty() => Event::LibraryShuffled {
            player: *player,
            order: crate::mulligan::shuffled(state, 0, state.zone(Zone::Library(*player)).to_vec()),
        },
        other => other.clone(),
    };
    // An event this batch cannot apply here leaves the library as it is; the batch's fold reports it.
    let _ = crate::fold::apply_event(state, &event);
    event
}

/// Whether the event moves a card from one zone to another, a discard included.
const fn moves_card(event: &Event) -> bool {
    matches!(
        event,
        Event::ZoneChanged { .. } | Event::CardDiscarded { .. }
    )
}

/// Whether the event draws from, takes from, puts into or reorders a library.
fn touches_library(event: &Event) -> bool {
    match event {
        Event::CardDrawn { .. }
        | Event::DrewFromEmptyLibrary { .. }
        | Event::LibraryShuffled { .. }
        | Event::LibraryRefilled { .. }
        | Event::LibraryBottomed { .. }
        | Event::LibraryInserted { .. } => true,
        Event::ZoneChanged { from, to, .. } => {
            matches!(from, Zone::Library(_)) || matches!(to, Zone::Library(_))
        }
        _ => false,
    }
}
