//! What a "would be put into a graveyard, exile it instead" replacement exiles is exiled with its source (CR 607.2a):
//! Gisa's creatures, the cards of Valgavoth and of Void Maw.

use std::collections::BTreeMap;

use mtg_core::ids::ObjectId;

use crate::ability_reader::clread27_reads_exiled;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::state::GameState;
use crate::zones::Zone;

/// The memories of the permanents whose replacement sent an object of the batch into exile (`exiled`, each with that
/// object), one for each object that ends up there: another effect may still have sent it elsewhere. A card that never asks
/// for them (Rest in Peace) keeps none.
pub(super) fn remembered(
    state: &GameState,
    exiled: &[(ObjectRef, ObjectId)],
    events: &[Event],
) -> Vec<Event> {
    let mut asks: BTreeMap<ObjectId, bool> = BTreeMap::new();
    exiled
        .iter()
        .filter(|(source, _)| {
            *asks.entry(source.id).or_insert_with(|| {
                state
                    .object(source.id)
                    .is_some_and(|object| clread27_reads_exiled(object.card()))
            })
        })
        .filter_map(|(source, object)| {
            let gone = events.iter().find(|event| moves_to_exile(event, *object))?;
            crate::memory::clread27_exiled_by(*source, gone, state)
        })
        .collect()
}

/// Whether the event is the move of `object` into exile.
fn moves_to_exile(event: &Event, object: ObjectId) -> bool {
    matches!(event, Event::ZoneChanged { object: moved, to: Zone::Exile, .. } if *moved == object)
}
