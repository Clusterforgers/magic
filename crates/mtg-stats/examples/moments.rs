//! Which moments does a game have? `cargo run -p mtg-stats --example moments -- [games] [first seed] [threads]`
//! plays bot games of every kind of table in turn (duels, four seats, Two-Headed Giant, Commander, a boss with much life
//! against three) and prints each game's moments, then per kind of table how many a game has and of which sort.
//! `-- film <kind> <seed> <file>` writes one of those games instead: its result, its moments and the steps the first
//! seat saw (`web/src/features/replay/dev/films/` holds some, compressed, for `/dev/replay`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::Event;
use mtg_protocol::events::{EventBatch, StepProjector};
use mtg_protocol::rest::ReplayMoment;
use mtg_stats::{Table, cut, facts_and_moments};
use mtg_testkit::brain::Level;
use serde_json::json;

#[path = "../tests/it/common.rs"]
#[allow(dead_code)]
mod common;

const KINDS: [&str; 5] = ["duel", "four", "giant", "commander", "boss"];

fn play(kind: usize, seed: u64) -> common::Game {
    let teams = |teams| HouseRules {
        teams: Some(teams),
        ..HouseRules::default()
    };
    match KINDS[kind] {
        "duel" => common::bots(
            Level::Normal,
            common::duels(2, seed, HouseRules::default()),
            seed,
        ),
        "four" => common::bots(
            Level::Normal,
            common::duels(4, seed, HouseRules::default()),
            seed,
        ),
        "giant" => {
            let rules = teams(Teams::even(TeamMode::TwoHeadedGiant, 2, 2));
            common::bots(Level::Normal, common::duels(4, seed, rules), seed)
        }
        "commander" => common::bots(Level::Easy, common::commanders(4, seed), seed),
        _ => {
            let mut table = Teams::even(TeamMode::Teams, 2, 2);
            table.seats = vec![0, 0, 0, 1];
            let mut setup = common::commanders(4, seed).with_house_rules(teams(table));
            setup.players[3].life = Some(110);
            common::bots(Level::Easy, setup, seed)
        }
    }
}

fn line(one: &ReplayMoment) -> String {
    let more = [
        one.against.map(|seat| format!("on {}", seat.index())),
        one.amount.map(|amount| format!("{amount}")),
        one.card.clone(),
        one.on.as_ref().map(|on| format!("({on})")),
    ];
    let more: Vec<String> = more.into_iter().flatten().collect();
    format!(
        "  {:>4}-{:<4} {:>3} {:?} seat {} {}",
        one.from,
        one.to,
        one.weight,
        one.kind,
        one.seat.index(),
        more.join(" ")
    )
}

fn film(kind: usize, seed: u64, file: &str) {
    let game = play(kind, seed);
    let table = Table::from_setup(&game.setup).unwrap();
    let (facts, moments) = facts_and_moments(&table, &game.events);
    let state = mtg_engine::replay(&game.setup, &[]).unwrap();
    let mut projector = StepProjector::new(state, vec![PlayerId::from_index(0)], 0);
    let steps: Vec<EventBatch> = cut(&game.events)
        .into_iter()
        .flat_map(|step| projector.step(step).unwrap())
        .collect();
    let result = game.events.iter().find_map(|event| match event {
        Event::GameEnded { result, .. } => Some(*result),
        _ => None,
    });
    println!("{} turns, {} steps", facts.turns, steps.len());
    let film = json!({ "result": result, "moments": moments, "steps": steps });
    std::fs::write(file, serde_json::to_string(&film).unwrap()).unwrap();
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if let [film_word, kind, seed, file] = words.as_slice()
        && film_word == "film"
    {
        let kind = KINDS.iter().position(|one| one == kind).unwrap();
        return film(kind, seed.parse().unwrap(), file);
    }
    let args: Vec<u64> = std::env::args()
        .skip(1)
        .map(|arg| arg.parse().unwrap())
        .collect();
    let games = args.first().copied().unwrap_or(20);
    let first = args.get(1).copied().unwrap_or(1);
    let next = AtomicU64::new(0);
    let sums: Mutex<BTreeMap<usize, Vec<Vec<ReplayMoment>>>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..args.get(2).copied().unwrap_or(4) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    if at >= games {
                        return;
                    }
                    let kind = usize::try_from(at).unwrap() % KINDS.len();
                    // A game that fails is a finding of its own; the others go on.
                    let Ok(game) = std::panic::catch_unwind(|| play(kind, first + at)) else {
                        println!("{} {}: FAILED", KINDS[kind], first + at);
                        continue;
                    };
                    let table = Table::from_setup(&game.setup).unwrap();
                    let (facts, found) = facts_and_moments(&table, &game.events);
                    let lines: Vec<String> = found.iter().map(line).collect();
                    println!(
                        "{} {}: {} turns, {} steps\n{}",
                        KINDS[kind],
                        first + at,
                        facts.turns,
                        cut(&game.events).len(),
                        lines.join("\n")
                    );
                    sums.lock().unwrap().entry(kind).or_default().push(found);
                }
            });
        }
    });
    for (kind, games) in sums.into_inner().unwrap() {
        let mut counts: Vec<usize> = games.iter().map(Vec::len).collect();
        counts.sort_unstable();
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for one in games.iter().flatten() {
            *kinds.entry(format!("{:?}", one.kind)).or_default() += 1;
        }
        println!("== {}: moments a game {counts:?}, {kinds:?}", KINDS[kind]);
    }
}
