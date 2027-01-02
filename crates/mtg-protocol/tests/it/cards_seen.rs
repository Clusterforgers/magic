//! Goal: in seeded four-seat Commander bot games the cards everybody has seen of the starting decks are the same whether they are kept from move to move or read from the log, marks only ever name a card the table's own side was shown by name, every card that lies open on the table is marked, no count passes the copies of its line, and nothing is told of commanders; decks without a picture are marked by their names.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::{CardDefinition, CardIdentity};
use mtg_core::ids::PlayerId;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameSetup};
use mtg_protocol::{
    CardsSeen, KeptViews, ListGroup, deck_lists, project_events, project_move, spectator_viewer,
};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::{RandomBot, commander_fuzz_setup};
use rstest::rstest;

const SEATS: usize = 4;

/// The seeded table with a picture for every card, so that its lists are told.
fn pictured(seed: u64) -> GameSetup {
    let mut setup = commander_fuzz_setup(SEATS, seed).expect("the corpus builds the decks");
    for seat in &mut setup.players {
        for card in seat.library.iter_mut().chain(&mut seat.commanders) {
            let mut def: CardDefinition = (**card).clone();
            def.identity = Some(CardIdentity {
                oracle_id: def.name.clone(),
                printing_id: None,
            });
            *card = Arc::new(def);
        }
    }
    setup
}

/// Plays `answers` answers of the seeded game over `setup`, calling `step` after each with the engine and the cards kept.
fn play(setup: &GameSetup, seed: u64, answers: usize, mut step: impl FnMut(&Engine, &CardsSeen)) {
    let mut bots: Vec<RandomBot> = (0u64..)
        .take(SEATS)
        .map(|seat| RandomBot::new(seed, seat))
        .collect();
    let mut engine = Engine::new(setup.clone()).expect("engine starts");
    let mut kept = KeptViews::default();
    kept.cards_seen(setup, engine.events()).unwrap();
    let table = spectator_viewer(engine.state());
    for _ in 0..answers {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = bots[decision.player.index()].choose(&decision);
        let before = engine.state().twin();
        let from_seq = engine.events().len() as u64;
        let events = apply_answer(&mut engine, &decision, answer).expect("bot answers are legal");
        let after = Some(engine.state());
        project_move(&before, after, &events, &[table], from_seq, &mut kept).unwrap();
        let marks = kept.cards_seen(setup, engine.events()).unwrap();
        step(&engine, &marks);
    }
}

#[rstest]
fn the_marks_kept_from_move_to_move_are_those_of_the_log(#[values(0, 1, 2)] seed: u64) {
    let setup = pictured(seed);
    let mut at = 0;
    play(&setup, seed, 160, |engine, kept| {
        at += 1;
        if at % 20 == 0 {
            let read = CardsSeen::of_log(&setup, engine.events()).unwrap();
            assert_eq!(kept.at(), read.at());
            assert_eq!(kept.since(None), read.since(None), "seed {seed}, move {at}");
            assert_eq!(kept.since(Some(&read)), Vec::new());
        }
    });
    assert!(at >= 100, "seed {seed}: only {at} moves");
}

#[rstest]
fn a_mark_names_a_card_the_table_was_shown_and_every_open_card_has_one(
    #[values(0, 1, 2)] seed: u64,
) {
    let setup = pictured(seed);
    let everyone: Vec<PlayerId> = (0..SEATS).map(PlayerId::from_index).collect();
    let lists = deck_lists(&setup, PlayerId::from_index(SEATS), &everyone);
    let mut last = None;
    let mut at = 0;
    play(&setup, seed, 1_000, |engine, kept| {
        at += 1;
        if at % 40 != 0 {
            return;
        }
        let mut open = BTreeSet::new();
        for object in engine.state().objects() {
            let shown = matches!(
                object.zone(),
                Zone::Battlefield | Zone::Graveyard(_) | Zone::Exile | Zone::Stack
            );
            if shown && object.face_down().is_none() && !object.is_token() {
                open.insert((object.owner(), object.own_card().name.clone()));
            }
        }
        last = Some((engine.events().to_vec(), kept.since(None), open));
    });
    let (events, marks, open) = last.unwrap();

    // The table's side is told what everybody is told, and no more.
    let start = mtg_engine::replay(&setup, &[]).unwrap();
    let table = [PlayerId::from_index(SEATS)];
    let mut told = String::new();
    let mut state = start;
    for (at, step) in events.chunks(1).enumerate() {
        let batch = project_events(&state, step, &table, at as u64).unwrap();
        told.push_str(&serde_json::to_string(&batch).unwrap());
        mtg_engine::apply_event(&mut state, &step[0]).unwrap();
    }
    eprintln!(
        "DEBUG {} {} {:?}",
        marks.len(),
        events.len(),
        events
            .iter()
            .filter(|e| format!("{e:?}").starts_with("TurnBegan"))
            .count()
    );
    assert!(marks.len() > 10, "seed {seed}: only {} marks", marks.len());
    for mark in &marks {
        let line = lists[mark.seat.index()]
            .cards
            .iter()
            .find(|line| line.name == mark.name)
            .unwrap();
        assert!(!matches!(
            line.group,
            ListGroup::Commander | ListGroup::Companion
        ));
        assert!(
            (1..=line.count).contains(&mark.count),
            "{mark:?} of {line:?}"
        );
        assert!(
            told.contains(&serde_json::to_string(&mark.name).unwrap()),
            "seed {seed}: the table never saw {mark:?}"
        );
    }
    for (seat, name) in open {
        let of_a_deck = lists[seat.index()].cards.iter().any(|line| {
            line.name == name && !matches!(line.group, ListGroup::Commander | ListGroup::Companion)
        });
        assert!(
            !of_a_deck
                || marks
                    .iter()
                    .any(|mark| mark.seat == seat && mark.name == name),
            "seed {seed}: {name} of {seat:?} lies open without a mark"
        );
    }
}

#[test]
fn a_deck_without_a_picture_is_marked_by_its_names() {
    let setup = commander_fuzz_setup(SEATS, 0).unwrap();
    let mut bare = setup;
    for seat in &mut bare.players {
        for card in seat.library.iter_mut().chain(&mut seat.commanders) {
            let mut def: CardDefinition = (**card).clone();
            def.identity = None;
            *card = Arc::new(def);
        }
    }
    let mut marks = Vec::new();
    play(&bare, 0, 400, |_, kept| marks = kept.since(None));
    assert_ne!(marks, []);
    assert!(marks.iter().all(|mark| mark.identity.is_none()));
}
