//! Playing on from a position of a game that is over (`docs/replays.md`, Play on): the position stands, and what nobody
//! may know of it is dealt anew.
//!
//! Whoever watched the game knows what each library held next, so the libraries are shuffled. A card whose place some
//! player knew by the rules keeps that place: put on top, scried, looked at, revealed. The shuffles are events, so the
//! new game's log replays like any other.

use std::collections::BTreeSet;

use mtg_core::ids::{ObjectId, PlayerId};

use crate::error::EngineError;
use crate::events::Event;
use crate::fold::apply_event;
use crate::mulligan::shuffled;
use crate::setup::GameSetup;
use crate::state::GameState;
use crate::zones::Zone;

/// The events that follow `events` when a game of `setup` goes on from there: every library, Attraction deck and
/// Contraption deck shuffled with the seed of `setup`, which must not be the seed `events` were made with. The cards
/// whose place a player knows stay where they are.
pub fn deal_on(setup: &GameSetup, events: &[Event]) -> Result<Vec<Event>, EngineError> {
    let mut state = GameState::from_setup(setup)?;
    let mut known = BTreeSet::new();
    for event in events {
        apply_event(&mut state, event)?;
        learn(&state, event, &mut known);
    }
    known.extend(seen_now(&state));
    let mut dealt = Vec::new();
    for player in players(&state) {
        let library = state.zone(Zone::Library(player));
        let hidden: Vec<ObjectId> = library
            .iter()
            .copied()
            .filter(|card| !known.contains(card))
            .collect();
        if hidden.len() < 2 {
            continue;
        }
        let offset = u64::try_from(dealt.len()).unwrap_or(u64::MAX);
        let mut anew = shuffled(&state, offset, hidden).into_iter();
        let order = library
            .iter()
            .map(|card| {
                if known.contains(card) {
                    *card
                } else {
                    anew.next().unwrap_or(*card)
                }
            })
            .collect();
        dealt.push(Event::LibraryShuffled { player, order });
    }
    let after = |dealt: &[Event]| u64::try_from(dealt.len()).unwrap_or(u64::MAX);
    dealt.extend(crate::un33_attractions::shuffles(&state, after(&dealt)));
    dealt.extend(crate::p170b_contraptions::shuffles(&state, after(&dealt)));
    Ok(dealt)
}

fn players(state: &GameState) -> Vec<PlayerId> {
    state
        .players()
        .iter()
        .map(crate::player::Player::id)
        .collect()
}

/// Adds to `known` the cards of a library whose place `event`, just folded into `state`, told some player, and takes out
/// those a shuffle hid again.
fn learn(state: &GameState, event: &Event, known: &mut BTreeSet<ObjectId>) {
    match event {
        Event::LibraryShuffled { player, .. } | Event::LibraryRefilled { player, .. } => {
            for card in state.zone(Zone::Library(*player)) {
                known.remove(card);
            }
        }
        Event::ZoneChanged {
            object,
            to: Zone::Library(_),
            ..
        } => {
            known.insert(*object);
        }
        Event::CardsBottomed { cards, .. }
        | Event::LibraryBottomed { cards, .. }
        | Event::LibraryInserted { cards, .. } => known.extend(cards),
        Event::LibraryLooked(looked) => known.extend(&looked.cards),
        Event::CardsFound(found) => known.extend(&found.cards),
        Event::Revealed(revealed) => known.extend(&revealed.cards),
        Event::Scried(scried) => known.extend(scried.top.iter().chain(&scried.bottom)),
        Event::Surveilled(surveilled) => known.extend(&surveilled.top),
        _ => {}
    }
}

/// The cards of the libraries some seat may identify now: shown by a rule or a resolution, or offered by a question.
fn seen_now(state: &GameState) -> Vec<ObjectId> {
    let seats = players(state);
    let mut seen: Vec<ObjectId> = seats
        .iter()
        .flat_map(|seat| crate::sight::offered_to(state, *seat))
        .collect();
    for owner in &seats {
        for card in state.zone(Zone::Library(*owner)) {
            if seats.iter().any(|seat| state.is_shown_to(*seat, *card)) {
                seen.push(*card);
            }
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    //! Goal: the deal keeps every card in its library and every other zone as it is, moves only cards whose place nobody
    //! knows, differs with the seed, and a card stays known through every way of learning its place until a shuffle.
    #![allow(clippy::unwrap_used)]
    use rstest::rstest;

    use super::*;
    use crate::engine::{Engine, replay};
    use crate::events::ZoneCause;
    use crate::fixtures::{creature, setup};
    use crate::library::{LibraryLooked, Revealed, Scried, Surveilled};

    const OWNER: PlayerId = PlayerId(0);
    const LIBRARY: Zone = Zone::Library(OWNER);

    fn game(seed: u64) -> GameSetup {
        let deck = |seat: u32| {
            (0..30)
                .map(|n| creature(&format!("Card {seat} {n}"), 2, 2))
                .collect()
        };
        let mut setup = setup(vec![Vec::new(), Vec::new()], vec![deck(0), deck(1)]);
        setup.seed = seed;
        setup
    }

    /// The log of a game that has begun, and the top ten cards of the first library, top first.
    fn begun() -> (Vec<Event>, Vec<ObjectId>) {
        let engine = Engine::new(game(1)).unwrap();
        let top = engine.state().zone(LIBRARY).iter().rev().take(10);
        (engine.events().to_vec(), top.copied().collect())
    }

    /// The place of `card` in the first library, counted from the top.
    fn place(state: &GameState, card: ObjectId) -> Option<usize> {
        state
            .zone(LIBRARY)
            .iter()
            .rev()
            .position(|held| *held == card)
    }

    #[rstest]
    #[case::looked(|top: &[ObjectId]| vec![Event::LibraryLooked(LibraryLooked { player: OWNER, cards: top[..3].to_vec() })], 3)]
    #[case::revealed(|top: &[ObjectId]| vec![Event::Revealed(Revealed { player: OWNER, cards: top[..2].to_vec() })], 2)]
    #[case::scried(|top: &[ObjectId]| vec![Event::Scried(Scried { player: OWNER, top: vec![top[1]], bottom: vec![top[0]] })], 2)]
    #[case::surveilled(|top: &[ObjectId]| vec![Event::Surveilled(Surveilled { player: OWNER, top: vec![top[1], top[0]], graveyard: Vec::new() })], 2)]
    #[case::bottomed(|top: &[ObjectId]| vec![Event::LibraryBottomed { player: OWNER, cards: top[..4].to_vec(), random: false }], 4)]
    #[case::put_back(|top: &[ObjectId]| vec![
        Event::ZoneChanged { object: top[0], from: LIBRARY, to: Zone::Hand(OWNER), cause: ZoneCause::Moved },
        Event::ZoneChanged { object: top[0], from: Zone::Hand(OWNER), to: LIBRARY, cause: ZoneCause::Moved },
    ], 1)]
    fn a_card_whose_place_is_known_stays_until_a_shuffle(
        #[case] told: fn(&[ObjectId]) -> Vec<Event>,
        #[case] cards: usize,
    ) {
        let (mut events, top) = begun();
        events.extend(told(&top));
        let before = replay(&game(1), &events).unwrap();
        for seed in 2..12 {
            let mut all = events.clone();
            all.extend(deal_on(&game(seed), &events).unwrap());
            let after = replay(&game(seed), &all).unwrap();
            for card in &top[..cards] {
                assert_eq!(place(&before, *card), place(&after, *card), "seed {seed}");
            }
        }
        // Once shuffled, the same cards lie elsewhere for some seed.
        let order = before.zone(LIBRARY).to_vec();
        events.push(Event::LibraryShuffled {
            player: OWNER,
            order,
        });
        let moved = (2..12).any(|seed| {
            let mut all = events.clone();
            all.extend(deal_on(&game(seed), &events).unwrap());
            let after = replay(&game(seed), &all).unwrap();
            top[..cards]
                .iter()
                .any(|card| place(&before, *card) != place(&after, *card))
        });
        assert!(moved);
    }

    #[test]
    fn a_deal_moves_cards_within_their_library_alone_and_differs_with_the_seed() {
        let (events, _) = begun();
        let before = replay(&game(1), &events).unwrap();
        let deals: Vec<Vec<Event>> = (2..6)
            .map(|seed| deal_on(&game(seed), &events).unwrap())
            .collect();
        assert!(deals.windows(2).all(|two| two[0] != two[1]));
        for dealt in deals {
            let mut all = events.clone();
            all.extend(dealt);
            let after = replay(&game(1), &all).unwrap();
            for player in players(&before) {
                let cards = |state: &GameState, zone| {
                    state
                        .zone(zone)
                        .iter()
                        .copied()
                        .collect::<BTreeSet<ObjectId>>()
                };
                let (library, hand) = (Zone::Library(player), Zone::Hand(player));
                assert_eq!(cards(&before, library), cards(&after, library));
                assert_ne!(before.zone(library), after.zone(library));
                assert_eq!(before.zone(hand), after.zone(hand));
            }
        }
    }
}
