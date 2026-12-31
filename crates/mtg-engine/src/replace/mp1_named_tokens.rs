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

/// The objects a name stands for, when it names objects alone.
fn objects_of(named: &[Target]) -> Option<Vec<ObjectId>> {
    let ids: Option<Vec<ObjectId>> = named
        .iter()
        .map(|one| match one {
            Target::Object(object) => Some(object.id),
            Target::Player(_) => None,
        })
        .collect();
    ids.filter(|ids| !ids.is_empty())
}

/// The token of the batch as it was that each token of `after` was made for: itself, the one it was made beside
/// (`twins`), or, for the tokens an effect made of its own accord, those of the same player shared out in their order.
fn made_for(
    before: &[(ObjectId, PlayerId)],
    after: &[(ObjectId, PlayerId)],
    twins: &[(ObjectId, ObjectId)],
) -> Vec<(ObjectId, ObjectId)> {
    let first = |id: ObjectId| {
        let mut id = id;
        while !before.iter().any(|(known, _)| *known == id) {
            id = twins.iter().find(|(_, twin)| *twin == id)?.0;
        }
        Some(id)
    };
    let mut made: Vec<(ObjectId, ObjectId)> = Vec::new();
    for (at, (id, player)) in after.iter().enumerate() {
        let known = first(*id).or_else(|| {
            let of = |(_, whose): &&(ObjectId, PlayerId)| whose == player;
            let strays = || after.iter().filter(|(id, _)| first(*id).is_none());
            let theirs: Vec<_> = before.iter().filter(of).collect();
            let place = after[..at]
                .iter()
                .filter(|(id, _)| first(*id).is_none())
                .filter(of)
                .count();
            let share = place * theirs.len() / strays().filter(of).count().max(1);
            theirs.get(share).map(|(id, _)| *id)
        });
        made.extend(known.map(|known| (known, *id)));
    }
    made
}

/// Has each name a step of the batch `proposed` gives to all the tokens it creates, or to all it creates under some of the
/// players ("each player creates ..."), stand for the tokens created for the same players in `events`, the batch after the
/// replacement effects. Several names that share out a player's tokens ("for each opponent, create ...", one name a
/// pass) share out those made in their place, each token by the one it was made for; so does a name for some of them,
/// which takes the `twins` of its own.
pub(super) fn renamed(proposed: &[Event], events: &mut [Event], twins: &[(ObjectId, ObjectId)]) {
    let before = tokens_of(proposed);
    if before.is_empty() {
        return;
    }
    let after = tokens_of(events);
    if before == after {
        return;
    }
    let names: Vec<Vec<ObjectId>> = events
        .iter()
        .filter_map(|event| match event {
            Event::StepDone { bound, .. } => Some(bound),
            _ => None,
        })
        .flatten()
        .filter_map(|(_, named)| objects_of(named))
        .collect();
    let named_once = |id: ObjectId| names.iter().any(|ids| ids.contains(&id));
    let made = made_for(&before, &after, twins);
    let twin = |id: ObjectId| twins.iter().any(|(_, twin)| *twin == id);
    for event in events {
        let Event::StepDone { bound, .. } = event else {
            continue;
        };
        for (_, named) in bound {
            let Some(ids) = objects_of(named) else {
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
            let all = theirs(&before);
            let now: Vec<ObjectId> = if ids == all {
                theirs(&after)
            } else if ids.iter().all(|id| all.contains(id)) {
                let shared = all.iter().all(|id| named_once(*id));
                let kept = |id: ObjectId| shared || ids.contains(&id) || twin(id);
                made.iter()
                    .filter(|(for_, id)| ids.contains(for_) && kept(*id))
                    .map(|(_, id)| *id)
                    .collect()
            } else {
                continue;
            };
            *named = now
                .into_iter()
                // A token is a new object: its zone-change counter starts at 0.
                .map(|id| Target::Object(ObjectRef { id, counter: 0 }))
                .collect();
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a name for all the tokens of a batch, or for all that were created under some of its players, stands for every
    //! token the replacement effects made under those players; names that share out a player's tokens share out those made
    //! beside or in place of them, and a name for some of them takes only what was made beside its own.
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
        renamed(&before, &mut events, &[]);
        assert_eq!(events.last(), Some(&named(expected)));
    }

    // Seat 0 makes the tokens 1 and 2, each named by a pass of its own unless the case names only the first.
    #[rstest]
    #[case::each_doubled(&[1, 3, 2, 4], &[(1, 3), (2, 4)], vec![vec![1], vec![2]], vec![vec![1, 3], vec![2, 4]])]
    #[case::doubled_twice(&[1, 5, 3, 6, 2, 7, 4, 8], &[(1, 3), (2, 4), (1, 5), (3, 6), (2, 7), (4, 8)], vec![vec![1], vec![2]], vec![vec![1, 5, 3, 6], vec![2, 7, 4, 8]])]
    #[case::one_more_of_the_last(&[1, 2, 3], &[(2, 3)], vec![vec![1], vec![2]], vec![vec![1], vec![2, 3]])]
    #[case::as_many_others_beside_them(&[1, 2, 3, 4], &[], vec![vec![1], vec![2]], vec![vec![1, 3], vec![2, 4]])]
    #[case::others_in_their_place(&[3, 4], &[], vec![vec![1], vec![2]], vec![vec![3], vec![4]])]
    #[case::one_named_and_doubled(&[1, 3, 2, 4], &[(1, 3), (2, 4)], vec![vec![1]], vec![vec![1, 3]])]
    #[case::one_named_beside_others(&[1, 2, 3, 4], &[], vec![vec![1]], vec![vec![1]])]
    fn names_that_share_out_the_tokens_share_out_the_added_ones(
        #[case] made: &[u64],
        #[case] twins: &[(u64, u64)],
        #[case] names: Vec<Vec<u64>>,
        #[case] expected: Vec<Vec<u64>>,
    ) {
        let before: Vec<Event> = [(1, 0), (2, 0)].map(created).into();
        let mut events: Vec<Event> = made.iter().map(|id| created((*id, 0))).collect();
        events.extend(names.iter().map(|ids| named(ids)));
        let twins: Vec<_> = (twins.iter())
            .map(|(of, twin)| (ObjectId(*of), ObjectId(*twin)))
            .collect();
        renamed(&before, &mut events, &twins);
        let after: Vec<Event> = expected.iter().map(|ids| named(ids)).collect();
        assert_eq!(events[made.len()..], after);
    }
}
