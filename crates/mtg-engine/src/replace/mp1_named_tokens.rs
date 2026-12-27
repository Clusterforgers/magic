//! What an effect does with the tokens it makes ("that token gains haste", "sacrifice them at the beginning of the next
//! end step") it does with every token made in their place: the tokens Doubling Season adds, the Squirrels of
//! Chatterfang and the Angels of Divine Visitation. The step that made the tokens named them before the replacement
//! effects applied, so its names are read again here.

use mtg_core::ids::{ObjectId, PlayerId};

use crate::choose::Target;
use crate::events::Event;
use crate::object::ObjectRef;

/// The tokens a batch creates, in order, each with whom it is created under.
fn tokens_of(events: &[Event]) -> Vec<(ObjectId, PlayerId)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::TokenCreated(token) => Some((token.object, token.controller)),
            _ => None,
        })
        .collect()
}

/// Has each name a step of the batch `proposed` gives to all the tokens it creates, or to all it creates under some of the
/// players ("each player creates ..."), stand for the tokens created for the same players in `events`, the batch after the
/// replacement effects.
pub(super) fn renamed(proposed: &[Event], events: &mut [Event]) {
    let before = tokens_of(proposed);
    if before.is_empty() {
        return;
    }
    let after = tokens_of(events);
    if before == after {
        return;
    }
    for event in events {
        let Event::StepDone { bound, .. } = event else {
            continue;
        };
        for (_, named) in bound {
            let ids: Option<Vec<ObjectId>> = named
                .iter()
                .map(|one| match one {
                    Target::Object(object) => Some(object.id),
                    Target::Player(_) => None,
                })
                .collect();
            let Some(ids) = ids.filter(|ids| !ids.is_empty()) else {
                continue;
            };
            let of: Vec<PlayerId> = before
                .iter()
                .filter(|(id, _)| ids.contains(id))
                .map(|(_, player)| *player)
                .collect();
            let theirs = |tokens: &[(ObjectId, PlayerId)]| -> Vec<ObjectId> {
                let theirs = tokens.iter().filter(|(_, player)| of.contains(player));
                theirs.map(|(id, _)| *id).collect()
            };
            if ids == theirs(&before) {
                *named = theirs(&after)
                    .into_iter()
                    // A token is a new object: its zone-change counter starts at 0.
                    .map(|id| Target::Object(ObjectRef { id, counter: 0 }))
                    .collect();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a name for all the tokens of a batch, or for all that were created under some of its players, stands for every
    //! token the replacement effects made under those players; a name for some of a player's tokens stays as it is.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use rstest::rstest;

    use super::*;
    use crate::tokens::TokenCreated;

    fn created((id, player): (u64, u64)) -> Event {
        Event::TokenCreated(TokenCreated {
            object: ObjectId(id),
            controller: PlayerId(player),
            name: "Token".into(),
            tapped: false,
            attacking: None,
            blocking: None,
            back_up: false,
            copy_of: None,
            definition: Arc::new(CardDefinition::new("Token")),
        })
    }

    fn named(ids: &[u64]) -> Event {
        let token = |id: &u64| {
            Target::Object(ObjectRef {
                id: ObjectId(*id),
                counter: 0,
            })
        };
        Event::StepDone {
            position: Vec::new(),
            bound: vec![("made".to_owned(), ids.iter().map(token).collect())],
            snapshots: Vec::new(),
            amounts: Vec::new(),
            branch: None,
        }
    }

    // Two tokens are proposed, 1 for seat 0 and 2 for seat 1 unless the case says otherwise.
    #[rstest]
    #[case::all_of_them(&[(1, 0), (2, 1)], &[1, 2], &[(1, 0), (3, 0), (2, 1)], &[1, 3, 2])]
    #[case::one_player_doubles(&[(1, 0), (2, 1)], &[1], &[(1, 0), (3, 0), (2, 1)], &[1, 3])]
    #[case::the_other_player_doubles(&[(1, 0), (2, 1)], &[1], &[(1, 0), (2, 1), (3, 1)], &[1])]
    #[case::others_in_their_place(&[(1, 0), (2, 1)], &[2], &[(1, 0), (4, 1), (5, 1)], &[4, 5])]
    #[case::some_of_a_players(&[(1, 0), (2, 0)], &[1], &[(1, 0), (2, 0), (3, 0)], &[1])]
    #[case::nothing_changed(&[(1, 0), (2, 1)], &[1], &[(1, 0), (2, 1)], &[1])]
    fn a_name_stands_for_what_was_made_for_the_same_players(
        #[case] proposed: &[(u64, u64)],
        #[case] name: &[u64],
        #[case] made: &[(u64, u64)],
        #[case] expected: &[u64],
    ) {
        let before: Vec<Event> = proposed.iter().copied().map(created).collect();
        let mut events: Vec<Event> = made.iter().copied().map(created).collect();
        events.push(named(name));
        renamed(&before, &mut events);
        assert_eq!(events.last(), Some(&named(expected)));
    }
}
