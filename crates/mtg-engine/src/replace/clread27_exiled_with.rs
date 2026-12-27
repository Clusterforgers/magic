//! What a "would be put into a graveyard, exile it instead" replacement exiles is exiled with its source (CR 607.2a):
//! Gisa's creatures, the cards of Valgavoth and of Void Maw.

use std::collections::BTreeMap;

use mtg_core::ids::ObjectId;

use crate::ability_reader::clread27_reads_exiled;
use crate::ce6_linked::Origin;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::state::GameState;
use crate::zones::Zone;

/// The memories of the permanents whose replacement sent an object of the batch into exile (`exiled`, each with that
/// object and where the ability comes from), one for each object that ends up there: another effect may still have sent it elsewhere. A card that never asks
/// for them (Rest in Peace) keeps none.
pub(super) fn remembered(
    state: &GameState,
    exiled: &[(ObjectRef, ObjectId, Option<Origin>)],
    events: &[Event],
) -> Vec<Event> {
    let mut asks: BTreeMap<ObjectId, bool> = BTreeMap::new();
    exiled
        .iter()
        .filter(|(source, _, _)| {
            *asks.entry(source.id).or_insert_with(|| {
                state
                    .object(source.id)
                    .is_some_and(|object| clread27_reads_exiled(object.card()))
            })
        })
        .filter_map(|(source, object, origin)| {
            let gone = events.iter().find(|event| moves_to_exile(event, *object))?;
            let whole = crate::memory::clread27_exiled_by(*source, gone, state)?;
            // An ability it has from elsewhere is linked to its own pair alone (CR 607.5).
            let apart = crate::ce6_linked::apart(origin.clone(), &whole);
            Some(std::iter::once(whole).chain(apart))
        })
        .flatten()
        .collect()
}

/// Whether the event is the move of `object` into exile.
fn moves_to_exile(event: &Event, object: ObjectId) -> bool {
    matches!(event, Event::ZoneChanged { object: moved, to: Zone::Exile, .. } if *moved == object)
}
