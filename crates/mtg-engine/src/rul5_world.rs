//! The world rule (CR 704.5k): of the world permanents on the battlefield only the newest stays, whoever controls them,
//! and none where the newest became world permanents together.

use mtg_core::card::Supertype;
use mtg_core::ids::ObjectId;

use crate::events::{Event, StateRule, ZoneCause};
use crate::state::GameState;
use crate::zones::Zone;

/// The permanents among `events`, one batch, that became world permanents, when there are several (CR 704.5k).
pub(crate) fn together(state: &GameState, events: &[Event]) -> Option<Event> {
    let mut objects: Vec<ObjectId> = Vec::new();
    for event in events {
        let object = match event {
            Event::ZoneChanged {
                object,
                to: Zone::Battlefield,
                ..
            } => *object,
            Event::TokenCreated(token) => token.object,
            Event::BecameCopy(copy) => copy.object,
            _ => continue,
        };
        if !objects.contains(&object) {
            objects.push(object);
        }
    }
    if objects.len() < 2 {
        return None;
    }
    objects.retain(|id| {
        (state.object(*id)).is_some_and(|object| object.zone() == Zone::Battlefield)
            && crate::characteristics::has_supertype(state, *id, Supertype::World)
    });
    (objects.len() > 1).then_some(Event::Ce8WorldsTogether { objects })
}

/// The world permanents that are put into their owners' graveyards for a newer one; those of `leaving` go anyway.
pub(crate) fn state_based(state: &GameState, leaving: &[ObjectId]) -> Vec<Event> {
    let mut worlds: Vec<_> = (state.zone(Zone::Battlefield).iter())
        .filter(|id| crate::characteristics::has_supertype(state, **id, Supertype::World))
        .filter_map(|id| state.object(*id))
        .collect();
    let since = |object: &&crate::object::GameObject| {
        let copied = (object.copy_effect()).map_or(0, crate::copies::CopyEffect::timestamp);
        (object.permanent()).map_or(0, |permanent| permanent.timestamp().max(copied))
    };
    let Some(newest) = worlds
        .iter()
        .max_by_key(|object| since(object))
        .map(|object| object.reference())
    else {
        return Vec::new();
    };
    let tied = state.ce8_worlds.contains(&newest)
        && (worlds.iter())
            .filter(|object| state.ce8_worlds.contains(&object.reference()))
            .count()
            > 1;
    worlds
        .retain(|object| (tied || object.reference() != newest) && !leaving.contains(&object.id()));
    worlds
        .into_iter()
        .map(|object| Event::ZoneChanged {
            object: object.id(),
            from: Zone::Battlefield,
            to: Zone::Graveyard(object.owner()),
            cause: ZoneCause::StateBased(StateRule::WorldRule),
        })
        .collect()
}
