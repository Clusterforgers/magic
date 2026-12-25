//! What it costs to count games: `cargo run --release -p mtg-stats --example fold_cost [games]` plays Commander games of
//! four bots and prints how long the table, the fold and the fold from stored JSON take for each.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Instant;

use mtg_stats::{Table, fold, fold_stored};
use mtg_testkit::fixture_decks::{commander_game, fixture_deck};
use mtg_testkit::play_game;

fn main() {
    let games: u64 = std::env::args()
        .nth(1)
        .map_or(5, |games| games.parse().unwrap());
    let mut names: Vec<String> = std::fs::read_dir(mtg_testkit::fixture_decks::deck_dir())
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".arena.txt").map(str::to_owned)
        })
        .collect();
    names.sort();
    let decks: Vec<_> = names
        .iter()
        .map(|name| fixture_deck(name).unwrap())
        .filter(|deck| !deck.commanders.is_empty())
        .collect();
    for seed in 0..games {
        let shift = usize::try_from(seed).unwrap();
        let picked: Vec<_> = (0..4)
            .map(|at| &decks[(at + shift) % decks.len()])
            .collect();
        let setup = commander_game(&picked, seed);
        let events = play_game(setup.clone(), seed).unwrap().events;
        let stored: Vec<_> = events
            .iter()
            .map(|event| serde_json::to_value(event).unwrap())
            .collect();
        let began = Instant::now();
        let table = Table::from_setup(&setup).unwrap();
        let laid = began.elapsed();
        let began = Instant::now();
        let facts = fold(&table, &events);
        let folded = began.elapsed();
        let began = Instant::now();
        assert_eq!(fold_stored(&table, stored), facts);
        let decoded = began.elapsed();
        let size = serde_json::to_string(&facts).unwrap().len();
        println!(
            "{} events, {} turns: table {laid:.1?}, fold {folded:.1?}, from JSON {decoded:.1?}, facts {size} bytes",
            events.len(),
            facts.turns
        );
    }
}
