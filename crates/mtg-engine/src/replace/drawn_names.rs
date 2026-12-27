//! The cards an effect names as drawn ("each opponent who drew a card this way") are the cards drawn after the replacement
//! effects: a draw replaced by something else is none, one doubled is two (CR 121.6). The step named them before those
//! effects applied, so its names are read again here.

use mtg_core::ids::ObjectId;

use crate::choose::Target;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::resolve::moved_count;
use crate::state::GameState;

/// The cards a batch draws, in order.
fn drawn(events: &[Event]) -> Vec<ObjectId> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::CardDrawn { object, .. } => Some(*object),
            _ => None,
        })
        .collect()
}

/// Has each name the step of the batch `proposed` gives to all the cards it draws stand for the cards drawn in `events`,
/// the batch after the replacement effects, and the number kept with it for how many those are.
pub(super) fn renamed(state: &GameState, proposed: &[Event], events: &mut [Event]) {
    let before = drawn(proposed);
    if before.is_empty() {
        return;
    }
    let after = drawn(events);
    if before == after {
        return;
    }
    let all: Vec<Target> = after
        .iter()
        .filter_map(|id| state.object(*id))
        // The card in the hand is a new object (CR 400.7).
        .map(|card| {
            Target::Object(ObjectRef {
                id: card.id(),
                counter: card.counter() + 1,
            })
        })
        .collect();
    for event in events {
        let Event::StepDone { bound, .. } = event else {
            continue;
        };
        let mut counts = Vec::new();
        for (name, named) in bound.iter_mut() {
            let ids = named.iter().map(|one| match one {
                Target::Object(object) => Some(object.id),
                Target::Player(_) => None,
            });
            if ids.eq(before.iter().copied().map(Some)) {
                named.clone_from(&all);
                counts.push((
                    moved_count(name, before.len()),
                    moved_count(name, after.len()),
                ));
            }
        }
        for (name, _) in bound {
            if let Some((_, now)) = counts.iter().find(|(was, _)| was == name) {
                name.clone_from(now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a name for the cards a step draws stands for the cards drawn after the replacement effects, none or more, with the number of them; a batch no effect changed, and a name for something else, stay as they are.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::state;
    use crate::zones::Zone;

    #[rstest]
    #[case::replaced(1, 0)]
    #[case::one_of_two_replaced(2, 1)]
    #[case::doubled(1, 2)]
    #[case::as_it_was(1, 1)]
    fn the_name_follows_the_draws(#[case] proposed: usize, #[case] made: usize) {
        let game = state(vec![vec![], vec![]], vec![vec![], vec![]]);
        let cards = game.zone(Zone::Library(PlayerId(0))).to_vec();
        let named = |many: usize| -> Vec<Target> {
            cards[..many]
                .iter()
                .map(|id| {
                    let counter = game.object(*id).unwrap().counter() + 1;
                    Target::Object(ObjectRef { id: *id, counter })
                })
                .collect()
        };
        let other = ("other".to_owned(), vec![Target::Player(PlayerId(0))]);
        let batch = |drawn: usize, bound: usize| -> Vec<Event> {
            let draws = cards[..drawn].iter().map(|id| Event::CardDrawn {
                player: PlayerId(0),
                object: *id,
            });
            let done = Event::StepDone {
                position: vec![1],
                bound: vec![
                    ("d".to_owned(), named(bound)),
                    (moved_count("d", bound), Vec::new()),
                    other.clone(),
                ],
                snapshots: Vec::new(),
                amounts: Vec::new(),
                branch: None,
            };
            draws.chain([done]).collect()
        };
        let mut events = batch(made, proposed);
        renamed(&game, &batch(proposed, proposed), &mut events);
        assert_eq!(events, batch(made, made));
    }
}
