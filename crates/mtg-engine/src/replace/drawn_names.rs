//! The cards an effect names as drawn ("each opponent who drew a card this way") are the cards drawn after the replacement
//! effects: a draw replaced by something else is none, one doubled is two (CR 121.6). The step named them before those
//! effects applied, so its names are read again here.

use mtg_core::ids::{ObjectId, PlayerId};

use crate::choose::Target;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::resolve::moved_count;
use crate::state::GameState;

/// The cards a batch draws with who draws them, in order.
fn drawn(events: &[Event]) -> Vec<(PlayerId, ObjectId)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::CardDrawn { player, object, .. } => Some((*player, *object)),
            _ => None,
        })
        .collect()
}

/// The cards of `draws` that `players` draw, or those the others do.
fn of(draws: &[(PlayerId, ObjectId)], players: &[PlayerId], them: bool) -> Vec<ObjectId> {
    draws
        .iter()
        .filter(|(player, _)| players.contains(player) == them)
        .map(|(_, card)| *card)
        .collect()
}

/// Has each name a step of the batch `proposed` gives to all the cards some players draw stand for the cards those players
/// draw in `events`, the batch after the replacement effects, and the number kept with it for how many those are. A card
/// another player draws in their place is none of theirs (CR 614.6), nor one more for who draws it.
pub(super) fn renamed(state: &GameState, proposed: &[Event], events: &mut [Event]) {
    let before = drawn(proposed);
    if before.is_empty() {
        return;
    }
    let after = drawn(events);
    if before == after {
        return;
    }
    for event in events {
        let Event::StepDone { bound, .. } = event else {
            continue;
        };
        let mut counts = Vec::new();
        for (name, named) in bound.iter_mut() {
            let ids: Vec<ObjectId> = named
                .iter()
                .filter_map(|one| one.object().map(|object| object.id))
                .collect();
            let players: Vec<PlayerId> = before
                .iter()
                .filter(|(_, card)| ids.contains(card))
                .map(|(player, _)| *player)
                .collect();
            if ids.is_empty() || ids.len() != named.len() || ids != of(&before, &players, true) {
                continue;
            }
            let taken = of(&before, &players, false)
                .len()
                .saturating_sub(of(&after, &players, false).len());
            let mut now = of(&after, &players, true);
            now.truncate(now.len().saturating_sub(taken));
            let was = ids.len();
            counts.push((moved_count(name, was), moved_count(name, now.len())));
            *named = now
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

    #[rstest]
    #[case::one_of_two_taken(2, 1)]
    #[case::both_taken(2, 0)]
    #[case::none_taken(2, 2)]
    fn a_card_another_player_draws_instead_is_none_of_theirs(
        #[case] draws: usize,
        #[case] kept: usize,
    ) {
        let game = state(vec![vec![], vec![]], vec![vec![], vec![]]);
        let cards = |seat: u64| game.zone(Zone::Library(PlayerId(seat))).to_vec();
        let draw = |seat: u64, at: usize| Event::CardDrawn {
            player: PlayerId(seat),
            object: cards(seat)[at],
        };
        let done = |mine: usize| {
            let named = cards(1).into_iter().take(mine).map(|id| {
                let counter = game.object(id).unwrap().counter() + 1;
                Target::Object(ObjectRef { id, counter })
            });
            Event::StepDone {
                position: vec![1],
                bound: vec![
                    ("d".to_owned(), named.collect()),
                    (moved_count("d", mine), Vec::new()),
                ],
                snapshots: Vec::new(),
                amounts: Vec::new(),
                branch: None,
            }
        };
        let proposed: Vec<Event> = (0..draws)
            .map(|at| draw(1, at))
            .chain([done(draws)])
            .collect();
        let made = |mine: usize| -> Vec<Event> {
            let own = (0..kept).map(|at| draw(1, at));
            let taken = (kept..draws).map(|at| draw(0, at - kept));
            own.chain(taken).chain([done(mine)]).collect()
        };
        let mut events = made(draws);
        renamed(&game, &proposed, &mut events);
        assert_eq!(events, made(kept));
    }
}
