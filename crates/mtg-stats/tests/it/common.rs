//! Bot games shared by the tests.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::{Event, GameSetup};
use mtg_testkit::brain::{Level, SeatBrain, brain};
use mtg_testkit::brain_decks::{Duel, duel_setup};
use mtg_testkit::fixture_decks::{FixtureDeck, commander_game, fixture_deck};
use mtg_testkit::harness::{PlayOptions, play_brains, play_game_with};

/// A finished bot game.
pub struct Game {
    pub seed: u64,
    pub setup: GameSetup,
    pub events: Vec<Event>,
}

/// Runs `work` for every number below `count`, spread over the machine's cores, in order.
pub fn on_cores<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..cores)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let at = next.fetch_add(1, Ordering::Relaxed);
                        if at >= count {
                            return mine;
                        }
                        mine.push((at, work(at)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect()
    });
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, result)| result).collect()
}

/// The duel decks of `seats` seats, turned by `seed`.
pub fn duels(seats: usize, seed: u64, house: HouseRules) -> GameSetup {
    let shift = usize::try_from(seed).unwrap();
    let decks: Vec<Duel> = (0..seats)
        .map(|seat| Duel::ALL[(seat + shift) % Duel::ALL.len()])
        .collect();
    duel_setup(&decks, seed, house).unwrap()
}

/// Plays `setup` with a bot of `level` in every seat, untimed.
pub fn bots(level: Level, setup: GameSetup, seed: u64) -> Game {
    let mut brains: Vec<Box<dyn SeatBrain>> = (0..setup.players.len())
        .map(|seat| brain(level, seed, PlayerId::from_index(seat), false))
        .collect();
    let options = PlayOptions {
        check_invariants: false,
        ..PlayOptions::default()
    };
    let events = play_brains(setup.clone(), seed, options, &mut brains)
        .unwrap()
        .events;
    Game {
        seed,
        setup,
        events,
    }
}

fn commander_decks() -> &'static [FixtureDeck] {
    static DECKS: OnceLock<Vec<FixtureDeck>> = OnceLock::new();
    DECKS.get_or_init(|| {
        let mut names: Vec<String> = std::fs::read_dir(mtg_testkit::fixture_decks::deck_dir())
            .unwrap()
            .filter_map(|entry| {
                let name = entry.unwrap().file_name().into_string().unwrap();
                name.strip_suffix(".arena.txt").map(str::to_owned)
            })
            .collect();
        names.sort();
        names
            .iter()
            .map(|name| fixture_deck(name).unwrap())
            .filter(|deck| !deck.commanders.is_empty())
            .collect()
    })
}

/// A Commander game of the fixture decks, turned by `seed`.
pub fn commanders(seats: usize, seed: u64) -> GameSetup {
    let decks = commander_decks();
    let shift = usize::try_from(seed).unwrap();
    let picked: Vec<&FixtureDeck> = (0..seats)
        .map(|seat| &decks[(seat + shift) % decks.len()])
        .collect();
    commander_game(&picked, seed)
}

/// Games of every kind of table: two to four seats, teams, Commander, and random bots that take manual actions.
pub fn games() -> &'static [Game] {
    static GAMES: OnceLock<Vec<Game>> = OnceLock::new();
    GAMES.get_or_init(|| {
        on_cores(16, |at| {
            let seed = 500 + u64::try_from(at).unwrap();
            let teams = |mode| HouseRules {
                teams: Some(Teams::even(mode, 2, 2)),
                ..HouseRules::default()
            };
            match at % 8 {
                0 | 1 => bots(Level::Normal, duels(2, seed, HouseRules::default()), seed),
                2 => bots(Level::Normal, duels(4, seed, HouseRules::default()), seed),
                3 => bots(Level::Easy, duels(4, seed, teams(TeamMode::Teams)), seed),
                4 => bots(
                    Level::Easy,
                    duels(4, seed, teams(TeamMode::TwoHeadedGiant)),
                    seed,
                ),
                5 => bots(Level::Easy, commanders(3, seed), seed),
                6 => bots(Level::Easy, commanders(4, seed), seed),
                _ => {
                    let setup = mtg_testkit::decks::fuzz_setup(3, seed);
                    let options = PlayOptions {
                        check_invariants: false,
                        manual_every: 40,
                        ..PlayOptions::default()
                    };
                    let events = play_game_with(setup.clone(), seed, options).unwrap().events;
                    Game {
                        seed,
                        setup,
                        events,
                    }
                }
            }
        })
    })
}
