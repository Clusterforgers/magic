//! What a step moved is what moves after the replacement effects (CR 614.6): a permanent that regenerates was not destroyed
//! (CR 701.19a). The step named what it moves before those effects applied, so its names are read again here. An "if you do"
//! is left alone: it asks whether the player chose to do it, whatever came of it (CR 118.12). Umbra armor changes what the
//! step destroys, so the step destroyed the Aura (CR 702.89a).

use mtg_core::ids::ObjectId;

use crate::choose::Target;
use crate::events::{Event, ZoneCause};
use crate::object::ObjectRef;
use crate::resolve::moved_count;
use crate::state::GameState;

/// Whether `events` move the object from one zone to another.
fn moves(events: &[Event], object: ObjectId) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::ZoneChanged { object: moved, .. } if *moved == object))
}

/// The Aura destroyed in place of `object`, as it is after `events`: one `proposed` does not move.
fn instead(
    state: &GameState,
    proposed: &[Event],
    events: &[Event],
    object: ObjectId,
) -> Option<ObjectRef> {
    events.iter().find_map(|event| {
        let Event::ZoneChanged {
            object: aura,
            cause: ZoneCause::Destroyed,
            ..
        } = event
        else {
            return None;
        };
        let live = state.object(*aura)?;
        let on_it = live
            .permanent
            .as_ref()
            .and_then(crate::object::PermanentState::attached_to)
            .is_some_and(|host| host.id == object);
        (on_it && !moves(proposed, *aura)).then(|| ObjectRef {
            id: *aura,
            counter: live.counter() + 1,
        })
    })
}

/// What the resolution under way named `name` before this batch.
fn named_before<'a>(state: &'a GameState, name: &str) -> Option<&'a Vec<Target>> {
    state.resolving()?.bindings().get(name)
}

/// Takes the objects the steps of the batch `proposed` meant to move that stay where they are in `events`, the batch after
/// the replacement effects, off the names and numbers of what was moved. A name this resolution gave before ("exile it,
/// then return it") goes on naming them where they lie.
pub(super) fn corrected(state: &GameState, proposed: &[Event], events: &mut [Event]) {
    let stays: Vec<ObjectId> = proposed
        .iter()
        .filter_map(|event| match event {
            Event::ZoneChanged { object, .. } if !moves(events, *object) => Some(*object),
            _ => None,
        })
        .collect();
    if stays.is_empty() {
        return;
    }
    let auras: Vec<(ObjectId, ObjectRef)> = stays
        .iter()
        .filter_map(|object| Some((*object, instead(state, proposed, events, *object)?)))
        .collect();
    for event in events.iter_mut() {
        let Event::StepDone { bound, .. } = event else {
            continue;
        };
        let mut counts = Vec::new();
        for (name, named) in bound.iter_mut() {
            let known = named_before(state, name).is_some();
            let mut stayed = 0;
            named.retain_mut(|one| {
                let Some(object) = one.object() else {
                    return true;
                };
                let moved = stays.contains(&object.id)
                    && state
                        .object(object.id)
                        .is_some_and(|live| live.counter() + 1 == object.counter);
                if !moved {
                    return true;
                }
                let aura = auras.iter().find(|(host, _)| *host == object.id);
                if let Some((_, aura)) = aura {
                    *one = Target::Object(*aura);
                    return true;
                }
                stayed += 1;
                *one = Target::Object(ObjectRef {
                    id: object.id,
                    counter: object.counter - 1,
                });
                known
            });
            if stayed > 0 {
                counts.push((name.clone(), stayed));
            }
        }
        bound.retain(|(name, named)| named_before(state, name) != Some(named));
        for (name, _) in bound.iter_mut() {
            let lowered = counts.iter().find_map(|(named, fewer)| {
                (*fewer..=proposed.len())
                    .find(|many| *name == moved_count(named, *many))
                    .map(|many| moved_count(named, many - fewer))
            });
            if let Some(lowered) = lowered {
                *name = lowered;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: what a step moved is what moves after the replacement effects: an object that stays is off the name and the number, one that goes to another zone is still on them, and "if you do" stays a yes.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);

    #[rstest]
    #[case::all_destroyed(&[true, true], Zone::Graveyard(ME))]
    #[case::one_regenerates(&[false, true], Zone::Graveyard(ME))]
    #[case::both_regenerate(&[false, false], Zone::Graveyard(ME))]
    #[case::exiled_instead(&[true, true], Zone::Exile)]
    #[case::one_regenerates_one_is_exiled(&[true, false], Zone::Exile)]
    fn a_step_did_what_is_left_of_it(#[case] left: &[bool], #[case] to: Zone) {
        let two = vec![creature("Bear", 2, 2), creature("Ogre", 3, 3)];
        let game = state(vec![vec![], vec![]], vec![two, vec![]]);
        let all = game.zone(Zone::Battlefield).to_vec();
        let gone = |id: &ObjectId, to: Zone| Event::ZoneChanged {
            object: *id,
            from: Zone::Battlefield,
            to,
            cause: ZoneCause::Destroyed,
        };
        let done = |moved: &[ObjectId]| {
            let named = moved.iter().map(|id| {
                let counter = game.object(*id).unwrap().counter() + 1;
                Target::Object(ObjectRef { id: *id, counter })
            });
            Event::StepDone {
                position: vec![1],
                bound: vec![
                    ("d".to_owned(), named.collect()),
                    (moved_count("d", moved.len()), Vec::new()),
                    ("?performed 0".to_owned(), vec![Target::Player(ME)]),
                ],
                snapshots: Vec::new(),
                amounts: Vec::new(),
                branch: None,
            }
        };
        let proposed: Vec<Event> = all
            .iter()
            .map(|id| gone(id, Zone::Graveyard(ME)))
            .chain([done(&all)])
            .collect();
        let rest: Vec<ObjectId> = all
            .iter()
            .zip(left)
            .filter(|(_, left)| **left)
            .map(|(id, _)| *id)
            .collect();
        let batch = |last: Event| -> Vec<Event> {
            rest.iter().map(|id| gone(id, to)).chain([last]).collect()
        };
        let mut events = batch(done(&all));
        corrected(&game, &proposed, &mut events);
        assert_eq!(events, batch(done(&rest)));
    }
}
