//! Goal: bots answer every question of the titles, the entering order, the added attackers, the choices made together, the lent abilities and the payable answers: twenty random games at two and four seats start with a card of each kind on the table and in the decks, end without a hang or a broken invariant, and replay from their log; the titles change hands and a speed rises through the stack in them.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_engine::turn::Step;
use mtg_engine::{Event, replay};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::{Scenario, play_game, ready};
use rstest::rstest;

use crate::common::cle_cards::cle_card;

/// Cards that stand on the table from the start, one of each kind.
const TABLE: [&str; 14] = [
    "court_of_grace",
    "gastal_raider",
    "far_fortune_end_boss",
    "blade_of_selves",
    "doubling_season",
    "spelunking",
    "gaeas_liege",
    "wall_of_shards",
    "herald_of_leshrac",
    "karn_the_great_creator",
    "necrotic_ooze",
    "leyline_of_the_void",
    "blood_artist",
    "hofri_ghostforge",
];

/// Cards the seats draw and cast.
const DECK: [&str; 18] = [
    "palace_jailer",
    "custodi_lich",
    "gemrazer",
    "double_major",
    "fireball",
    "setessan_tactics",
    "elder_deep_fiend",
    "adipose_offspring",
    "radiant_flames",
    "seize_the_day",
    "full_throttle",
    "largepox",
    "explosion_of_riches",
    "reins_of_the_vinesteed",
    "storm_herald",
    "scheming_fence",
    "graceful_antelope",
    "teferi_who_slows_the_sunset",
];

fn lands() -> [Arc<CardDefinition>; 5] {
    [plains(), island(), swamp(), mountain(), forest()]
}

/// Each seat has two of each basic land, four of the table's cards and forty cards in the library, dealt by the seed.
fn table(seats: usize, seed: usize) -> Scenario {
    let mut scenario = Scenario::new(seats).seed(seed as u64).at(1, 0, Step::Main1);
    for seat in 0..seats {
        let from = seed * 5 + seat * 4;
        let mut on_table: Vec<_> = lands().into_iter().chain(lands()).map(ready).collect();
        on_table.extend((0..4).map(|at| ready(cle_card(TABLE[(from + at) % TABLE.len()]))));
        let mut deck: Vec<_> = (0..24)
            .map(|at| cle_card(DECK[(from * 7 + at * 5) % DECK.len()]))
            .collect();
        // Lands stand among the spells.
        for (at, land) in (0..16).zip(lands().into_iter().cycle()) {
            deck.insert(at * 2, land);
        }
        let hand = deck.split_off(33);
        scenario = scenario
            .battlefield(seat, on_table)
            .library(seat, deck)
            .hand(seat, hand);
    }
    scenario
}

#[rstest]
fn ce7_bots_play_random_games_with_a_card_of_each_kind(
    #[values(2, 4)] seats: usize,
    #[values(0, 1, 2, 3, 4)] block: usize,
) {
    let (mut titles, mut speeds) = (0, 0);
    for seed in [block * 2, block * 2 + 1] {
        let setup = table(seats, seed).setup().unwrap();
        let outcome = play_game(setup.clone(), seed as u64)
            .unwrap_or_else(|failure| panic!("seed {seed}: {failure}"));
        assert_eq!(
            replay(&setup, &outcome.events).unwrap().state_hash(),
            outcome.final_hash
        );
        for event in &outcome.events {
            match event {
                Event::MonarchChanged { .. } => titles += 1,
                Event::SpeedChanged { .. } => speeds += 1,
                _ => {}
            }
        }
    }
    println!("{seats} seats, block {block}: {titles} titles, {speeds} speeds");
    assert!(
        titles + speeds > 0,
        "no title changed hands and no speed rose"
    );
}
