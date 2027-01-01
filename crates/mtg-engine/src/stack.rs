//! The stack and the order in which players act or order triggers.

use mtg_core::ids::{ObjectId, PlayerId};

use crate::attach;
use crate::battle;
use crate::events::{Event, ResolutionOutcome};
use crate::loyalty;
use crate::mulligan::shuffled;
use crate::object::ObjectKind;
use crate::resolve;
use crate::saga;
use crate::state::GameState;
use crate::zones::Zone;

/// Active-player-nonactive-player order over the players still in the game (CR 101.4).
///
/// Simultaneous triggered abilities will be put on the stack in this order.
pub fn apnap_order(state: &GameState) -> Vec<PlayerId> {
    state.turn_order_from(state.turn().active())
}

/// The events that start resolving the top object of the stack, if any.
///
/// An ability, and a spell with rules to run, begins a resolution that runs its effects step by step; any
/// other spell (a permanent, or a card whose text is left to the table) has no steps and just resolves, and a
/// planeswalker comes in with its loyalty counters in the same batch (CR 306.5b) and a Saga with a lore counter.
pub(crate) fn resolve_top(state: &GameState) -> Option<Vec<Event>> {
    let object = state.object(*state.stack().last()?)?;
    let id = object.id();
    Some(if resolve::runs_effects(state, object) {
        vec![Event::ResolutionBegan { object: id }]
    } else if attach::is_aura_spell(state, id)
        && !object.bestowed()
        && attach::spell_host(state, id).is_none()
    {
        // Its target is no longer legal, so the Aura does not resolve and goes to its owner's graveyard (CR 608.2b); a
        // bestowed Aura spell resolves as a creature spell instead and enters unattached (CR 702.103e).
        vec![
            Event::ResolutionBegan { object: id },
            Event::ResolutionEnded {
                object: id,
                outcome: ResolutionOutcome::Fizzled,
            },
        ]
    } else {
        resolved(state, id)
    })
}

/// A permanent spell resolving: the spell, then the loyalty counters a planeswalker and the lore counter a Saga enter with, what the
/// riders of the mana spent on it give it, the host an Aura enters attached to (CR 303.4f), and the delayed trigger of the way
/// it was cast.
pub(crate) fn resolved(state: &GameState, id: ObjectId) -> Vec<Event> {
    let mut events = vec![Event::SpellResolved { object: id }];
    events.extend(entering_counters(state, id));
    events.extend(crate::announce::r6012f_any_amount::r6012f_entering(
        state, id,
    ));
    events.extend(crate::spend_rider::entering(state, id));
    let ridden = crate::r401_riders::r401_entering(state, id, &events);
    events.extend(ridden);
    events.extend(attach::entering(state, id));
    events.extend(crate::cle_resolution_riders::cle_entering(state, id));
    events.extend(copied_omen(state, id));
    events
}

/// The shuffle of the library of the owner of the resolved copy of an Omen: the copy is shuffled into it and ceases to
/// exist, the library is shuffled all the same (CR 720.3d).
fn copied_omen(state: &GameState, id: ObjectId) -> Option<Event> {
    let copy = state.object(id).filter(|spell| {
        spell.kind() == ObjectKind::Token
            && spell.card().subtypes.iter().any(|kind| kind.0 == "Omen")
    })?;
    let player = copy.owner();
    let order = shuffled(state, 0, state.zone(Zone::Library(player)).to_vec());
    state
        .is_alive(player)
        .then_some(Event::LibraryShuffled { player, order })
}

/// The counters a permanent card enters with (loyalty, defense, lore), proposed with the event that moves it: a
/// resolving spell and a played land both use it.
pub(crate) fn entering_counters(state: &GameState, id: ObjectId) -> Vec<Event> {
    let mut events = Vec::new();
    events.extend(loyalty::entering(state, id));
    events.extend(battle::entering(state, id));
    events.extend(saga::entering(state, id));
    events
}

/// The land play of `object` with the counters it enters with.
pub(crate) fn land_played(
    state: &GameState,
    player: PlayerId,
    object: ObjectId,
    (face, through): (Option<u8>, Option<u8>),
) -> Vec<Event> {
    let mut events = vec![Event::LandPlayed {
        player,
        object,
        face,
        through,
    }];
    events.extend(entering_counters(state, object));
    let ridden = crate::r401_riders::played(
        &state.with_face(object, face),
        player,
        object,
        (face, through),
        &events,
    );
    events.extend(ridden);
    events
}
