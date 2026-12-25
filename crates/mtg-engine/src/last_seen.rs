//! Last known information of what the abilities on the stack are about (CR 113.7a, 608.2h): their source and the objects
//! of their event are read as they last existed on the battlefield, not as they were when the ability went on the stack.
//! What leaves in one run of events is read as it was before the first of them, so permanents that leave together, a
//! creature with its Equipment, see each other; what was attached to one that is read is kept beside it.

use std::collections::{BTreeMap, BTreeSet};

use mtg_core::ids::ObjectId;

use crate::abilities::AbilityObject;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::snapshot::{Snapshot, snapshot};
use crate::state::GameState;
use crate::zones::Zone;

/// Whether the event before was one of a run in which permanents leave the battlefield.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Run {
    /// Nothing left with it.
    #[default]
    Over,
    /// A permanent left with it, so the next that leaves is read as it was before the run.
    Leaving,
}

/// The snapshots an ability on the stack reads its objects by once they have left.
fn kept(ability: &AbilityObject) -> impl Iterator<Item = &Snapshot> {
    let caused = ability.cause.iter().flat_map(|cause| &cause.snapshots);
    std::iter::once(&ability.snapshot).chain(caused)
}

/// Before `event`: when it is the first of a run in which permanents leave, the abilities on the stack keep the
/// permanents they read as they are now.
pub(crate) fn before(state: &mut GameState, event: &Event) {
    let leaves = matches!(
        event,
        Event::ZoneChanged {
            from: Zone::Battlefield,
            ..
        } | Event::CreatureDied { .. }
            | Event::ObjectLeftGame { .. }
    );
    let now = if leaves { Run::Leaving } else { Run::Over };
    let goes_on = std::mem::replace(&mut state.leaving, now) == Run::Leaving;
    if !leaves || goes_on || state.stack().is_empty() {
        return;
    }
    let read: BTreeSet<ObjectRef> = state
        .stack()
        .iter()
        .filter_map(|id| state.object(*id)?.ability())
        .flat_map(kept)
        .filter(|shot| shot.zone == Zone::Battlefield)
        .map(Snapshot::reference)
        .filter(|named| {
            (state.object(named.id)).is_some_and(|object| object.counter() == named.counter)
        })
        .collect();
    if read.is_empty() {
        return;
    }
    let now: BTreeMap<ObjectRef, Snapshot> = read
        .into_iter()
        .filter_map(|named| Some((named, snapshot(state, named.id)?)))
        .collect();
    let attached: BTreeMap<ObjectId, Snapshot> = (now.values())
        .flat_map(|shot| &shot.attachments)
        .filter_map(|id| Some((*id, snapshot(state, *id)?)))
        .collect();
    let abilities: Vec<ObjectId> = state.stack().to_vec();
    for id in abilities {
        // Only an ability that reads one of them is written to: the objects are shared until then.
        let reads = (state.object(id).and_then(|object| object.ability()))
            .is_some_and(|ability| kept(ability).any(|shot| now.contains_key(&shot.reference())));
        let Some(ability) = reads
            .then(|| state.objects.get_mut(&id))
            .flatten()
            .and_then(|object| object.ability.as_mut())
        else {
            continue;
        };
        let caused = ability
            .cause
            .iter_mut()
            .flat_map(|cause| &mut cause.snapshots);
        for shot in std::iter::once(&mut ability.snapshot).chain(caused) {
            let Some(now) = now.get(&shot.reference()) else {
                continue;
            };
            shot.clone_from(now);
            let beside = now.attachments.iter().filter_map(|id| attached.get(id));
            ability.attached.extend(beside.cloned());
        }
    }
}
