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
use crate::zones::Zone;

/// Whether `events` move the object from one zone to another.
fn moves(events: &[Event], object: ObjectId) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::ZoneChanged { object: moved, .. } if *moved == object))
}

/// Whether the object was to be put onto the battlefield and goes somewhere else instead, which puts nothing there.
fn kept_off(proposed: &[Event], events: &[Event], object: ObjectId) -> bool {
    let enters = |events: &[Event]| {
        events.iter().find_map(|event| match event {
            Event::ZoneChanged {
                object: moved, to, ..
            } if *moved == object => Some(*to == Zone::Battlefield),
            _ => None,
        })
    };
    enters(proposed) == Some(true) && enters(events) == Some(false)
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
/// then return it") goes on naming them where they lie. A card that goes elsewhere instead of onto the battlefield was not
/// put onto it ("if you put fewer than two lands onto the battlefield this way"): the name holds it where it went, and the
/// number leaves it out.
pub(super) fn corrected(state: &GameState, proposed: &[Event], events: &mut [Event]) {
    let stays: Vec<ObjectId> = proposed
        .iter()
        .filter_map(|event| match event {
            Event::ZoneChanged { object, .. } if !moves(events, *object) => Some(*object),
            _ => None,
        })
        .collect();
    let missed: Vec<ObjectId> = proposed
        .iter()
        .filter_map(|event| match event {
            Event::ZoneChanged { object, .. } if kept_off(proposed, events, *object) => {
                Some(*object)
            }
            _ => None,
        })
        .collect();
    if stays.is_empty() && missed.is_empty() {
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
                let renewed = state
                    .object(object.id)
                    .is_some_and(|live| live.counter() + 1 == object.counter);
                if renewed && missed.contains(&object.id) {
                    // It is still the card the step names ("you lose life equal to its mana value"), and only not counted.
                    stayed += 1;
                    return true;
                }
                let moved = stays.contains(&object.id) && renewed;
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

    /// Cards put onto the battlefield, of which some go to exile instead: only those that arrive were put there, and a step
    /// that meant to move them elsewhere moved them all the same.
    #[rstest]
    #[case::onto_the_battlefield(Zone::Battlefield, 1)]
    #[case::into_the_hand(Zone::Hand(ME), 2)]
    fn a_card_kept_off_the_battlefield_was_not_put_there(#[case] to: Zone, #[case] put: usize) {
        let two = vec![creature("Bear", 2, 2), creature("Ogre", 3, 3)];
        let game = state(vec![two, vec![]], vec![vec![], vec![]]);
        let all = game.zone(Zone::Hand(ME)).to_vec();
        let moved = |id: ObjectId, to: Zone| Event::ZoneChanged {
            object: id,
            from: Zone::Hand(ME),
            to,
            cause: ZoneCause::Moved,
        };
        let named = |put: usize| {
            let named = all.iter().map(|id| {
                let counter = game.object(*id).unwrap().counter() + 1;
                Target::Object(ObjectRef { id: *id, counter })
            });
            Event::StepDone {
                position: vec![1],
                bound: vec![
                    ("d".to_owned(), named.collect()),
                    (moved_count("d", put), Vec::new()),
                ],
                snapshots: Vec::new(),
                amounts: Vec::new(),
                branch: None,
            }
        };
        let proposed = [moved(all[0], to), moved(all[1], to), named(2)];
        let mut events = vec![moved(all[0], to), moved(all[1], Zone::Exile), named(2)];
        corrected(&game, &proposed, &mut events);
        assert_eq!(events[2], named(put));
    }
}
