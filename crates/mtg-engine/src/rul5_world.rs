//! The world rule (CR 704.5k): of the world permanents on the battlefield only the newest stays, whoever controls them.

use mtg_core::card::Supertype;
use mtg_core::ids::ObjectId;

use crate::events::{Event, StateRule, ZoneCause};
use crate::state::GameState;
use crate::zones::Zone;

/// The world permanents that are put into their owners' graveyards for a newer one; those of `leaving` go anyway.
pub(crate) fn state_based(state: &GameState, leaving: &[ObjectId]) -> Vec<Event> {
    let mut worlds: Vec<_> = (state.zone(Zone::Battlefield).iter())
        .filter(|id| crate::characteristics::has_supertype(state, **id, Supertype::World))
        .filter_map(|id| state.object(*id))
        .collect();
    let since = |object: &&crate::object::GameObject| {
        (object.permanent()).map_or(0, crate::object::PermanentState::timestamp)
    };
    let Some(newest) = worlds
        .iter()
        .max_by_key(|object| since(object))
        .map(|object| object.id())
    else {
        return Vec::new();
    };
    worlds.retain(|object| object.id() != newest && !leaving.contains(&object.id()));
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
