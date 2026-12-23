//! What an effect does with the tokens it makes ("that token gains haste", "sacrifice them at the beginning of the next
//! end step") it does with every token made in their place: the tokens Doubling Season adds, the Squirrels of
//! Chatterfang and the Angels of Divine Visitation. The step that made the tokens named them before the replacement
//! effects applied, so its names are read again here.

use mtg_core::ids::ObjectId;

use crate::choose::Target;
use crate::events::Event;
use crate::object::ObjectRef;

/// The tokens a batch creates, in order.
fn tokens_of(events: &[Event]) -> Vec<ObjectId> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::TokenCreated(token) => Some(token.object),
            _ => None,
        })
        .collect()
}

/// Has each name the step of the batch `proposed` gives to all the tokens it creates stand for the tokens created in
/// `events`, the batch after the replacement effects.
pub(super) fn renamed(proposed: &[Event], events: &mut [Event]) {
    let before = tokens_of(proposed);
    if before.is_empty() {
        return;
    }
    let after = tokens_of(events);
    if before == after {
        return;
    }
    let all: Vec<Target> = after
        .into_iter()
        // A token is a new object: its zone-change counter starts at 0.
        .map(|id| Target::Object(ObjectRef { id, counter: 0 }))
        .collect();
    for event in events {
        let Event::StepDone { bound, .. } = event else {
            continue;
        };
        for (_, named) in bound {
            let ids = named.iter().map(|one| match one {
                Target::Object(object) => Some(object.id),
                Target::Player(_) => None,
            });
            if ids.eq(before.iter().copied().map(Some)) {
                named.clone_from(&all);
            }
        }
    }
}
