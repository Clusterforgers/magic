//! Linked abilities (CR 607): which ability of a permanent exiled a card. A pair a permanent gained from one effect, or
//! has as a copy, is linked to itself alone (CR 607.5): "a card exiled with this creature" in it finds no card another
//! ability of the same permanent exiled.
//!
//! A permanent remembers every card it exiled in its `exiled` slot; what an ability that is not its own exiled is held a
//! second time in a slot named by where that ability comes from.

use mtg_cards::ability::Ability;
use mtg_cards::definition::CardDefinition;
use mtg_cards::refs::EXILED_SLOT;

use crate::abilities::{AbilityRef, AbilitySource, Grant};
use crate::ability_reader::rules_of_every_face;
use crate::events::Event;
use crate::memory::{Remembered, recall};
use crate::object::{GameObject, ObjectRef};
use crate::state::GameState;

/// The prefix of the slot that holds what abilities of one origin exiled; a card file cannot name such a slot.
const APART: &str = "~exiled by ";

/// Where an ability of a permanent comes from, for the abilities it is linked to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    /// Its own card, or an ability of itself that grants it.
    Own,
    /// A copy it became or an effect that gave the ability, by a name no other origin has.
    Apart(String),
}

/// Whether the card prints the ability, on whichever face.
fn prints(card: &CardDefinition, rules: &Ability) -> bool {
    rules_of_every_face(card).any(|own| **own == *rules)
}

/// Where the ability `rules` of `object`, which `source` says it has, comes from.
fn origin_of(
    state: &GameState,
    object: &GameObject,
    source: AbilitySource,
    rules: &Ability,
) -> Origin {
    match source {
        AbilitySource::Printed | AbilitySource::PrintedKeyword(_) => {
            if object.copy_effect().is_none() || prints(object.own_card(), rules) {
                Origin::Own
            } else {
                Origin::Apart(format!("copy {}", object.card().name))
            }
        }
        AbilitySource::Granted(grant) | AbilitySource::GrantedKeyword(grant) => match grant {
            Grant::Effect(id) => {
                let by_itself = state
                    .effects()
                    .iter()
                    .find(|effect| effect.id == id)
                    .and_then(|effect| effect.source)
                    .is_some_and(|by| by.id == object.id());
                if by_itself {
                    Origin::Own
                } else {
                    Origin::Apart(format!("effect {}", id.0))
                }
            }
            Grant::Borrowed { donor, .. } | Grant::R111Lent { donor, .. } => {
                Origin::Apart(format!("lent {}", donor.0))
            }
            Grant::Static { source, .. } if source != object.id() => {
                Origin::Apart(format!("static {}", source.0))
            }
            _ => Origin::Own,
        },
        AbilitySource::R111WayRider => Origin::Own,
    }
}

/// Where the activated ability at `address` comes from.
pub(crate) fn of_ability(
    state: &GameState,
    address: AbilityRef,
    rules: &Ability,
) -> Option<Origin> {
    let object = state.object(address.object)?;
    Some(origin_of(state, object, address.source, rules))
}

/// Where the abilities a permanent that is a copy has as one come from.
pub(crate) fn of_copy(state: &GameState, source: ObjectRef) -> Option<Origin> {
    let object = state
        .object(source.id)
        .filter(|object| object.counter() == source.counter && object.copy_effect().is_some())?;
    Some(Origin::Apart(format!("copy {}", object.card().name)))
}

/// Where the ability `stack` holds comes from; `None` for a spell, for an ability whose source is gone and for a delayed
/// trigger of a permanent that is a copy, which does not say which of its abilities set it up.
pub(crate) fn of_stack(state: &GameState, stack: mtg_core::ids::ObjectId) -> Option<Origin> {
    let sheet = state.object(stack)?.ability()?;
    let source = state
        .object(sheet.source().id)
        .filter(|object| object.counter() == sheet.source().counter)?;
    if sheet.delayed().is_some() && source.copy_effect().is_some() {
        return None;
    }
    Some(origin_of(state, source, sheet.origin(), sheet.rules()))
}

/// The event that holds the cards of `remembered`, exiled by an ability of the origin, apart from those of others.
pub(crate) fn apart(origin: Option<Origin>, remembered: &Event) -> Option<Event> {
    let (Some(Origin::Apart(name)), Event::Remembered(change)) = (origin, remembered) else {
        return None;
    };
    Some(Event::Remembered(Box::new(Remembered {
        slot: format!("{APART}{name}"),
        ..Remembered::clone(change)
    })))
}

/// Whether an ability of the origin finds `card` among what `source` exiled: its own origin's cards alone, and for an
/// ability of the permanent's own card those no other origin exiled.
pub(crate) fn linked(
    state: &GameState,
    source: ObjectRef,
    origin: &Origin,
    card: ObjectRef,
) -> bool {
    match origin {
        Origin::Apart(name) => recall(state, source, &format!("{APART}{name}")).contains(&card),
        Origin::Own => !state
            .memory
            .range((source, APART.to_owned())..)
            .take_while(|((held, slot), _)| *held == source && slot.starts_with(APART))
            .any(|((_, slot), _)| recall(state, source, slot).contains(&card)),
    }
}

/// The cards `source` exiled that are still where they were put, for an ability of the origin; all of them when it is
/// not known which ability asks.
pub(crate) fn exiled(
    state: &GameState,
    source: ObjectRef,
    origin: Option<&Origin>,
) -> Vec<ObjectRef> {
    let mut cards = recall(state, source, EXILED_SLOT);
    if let Some(origin) = origin {
        cards.retain(|card| linked(state, source, origin, *card));
    }
    cards
}
