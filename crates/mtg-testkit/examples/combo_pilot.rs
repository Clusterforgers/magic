//! What bots do about a player who wins with combos: `cargo run --release -p mtg-testkit --example combo_pilot --
//! <level> <other level> [deals] [seats] [first seed] [threads]` seats a pilot (`brain/combo/pilot.rs`, the same in every
//! game) with a deck of combos and bots with a deck of answers against it. Each deal is played twice: all bots of the
//! first level, then all of the other one, or with `MIXED=1` (three seats) one of each, which then swap. It prints how
//! often the pilot wins in either, the paired difference with its 95% interval, the pilot's wins with a combo, and the
//! time of an answer. `CROWD=1` prints what stands at the table every hundredth answer, `ROOM=1` tells what stood against the pilot in the games it won (`room`). The levels are names of `config` (`hard*1:combos=2`); `MINUTES=<n>` starts no deal after so long.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mtg_core::halt::{self, Halt};
use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::{Decision, Engine, GameResult};
use mtg_testkit::brain::combo::pilot::Pilot;
use mtg_testkit::brain::knobs::Knobs;
use mtg_testkit::brain::windows::{Seated, Windows};
use mtg_testkit::brain::{SeatBrain, Settings, given_up};
use mtg_testkit::harness::{PlayOptions, play_brains};
use mtg_testkit::pilot_decks::pilot_setup;

#[allow(dead_code)]
#[path = "config/mod.rs"]
mod config;
mod room;

/// An answer that takes longer is told.
const SLOW: Duration = Duration::from_secs(5);
/// And one that takes so long is given up.
const GIVEN_UP: Duration = Duration::from_secs(8);

/// The time and number of the answers of one side.
type Spent = Arc<Mutex<(Duration, u64)>>;

/// Prints what stands at the table every hundredth answer, for `CROWD=1`: what holds a slow game up.
fn tell_crowd(table: &Engine) {
    static GIVEN: AtomicU64 = AtomicU64::new(0);
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let given = GIVEN.fetch_add(1, Ordering::Relaxed);
    if !given.is_multiple_of(100) {
        return;
    }
    let since = LAST.lock().unwrap().replace(Instant::now());
    let state = table.state();
    let mut names: std::collections::BTreeMap<String, usize> = Default::default();
    for id in state.zone(mtg_engine::zones::Zone::Battlefield) {
        *names
            .entry(state.object(*id).unwrap().card().name.clone())
            .or_default() += 1;
    }
    let field: usize = names.values().sum();
    let mut names: Vec<(usize, String)> = names.into_iter().map(|(name, n)| (n, name)).collect();
    names.sort_unstable_by(|a, b| b.cmp(a));
    names.truncate(6);
    println!(
        "  {given} answers, t{} {:?}, last hundred {:.2} s, {} events, {field} permanents, stack {}, {names:?}",
        state.turn().number(),
        state.turn().step(),
        since.map_or(0.0, |since| since.elapsed().as_secs_f64()),
        table.events().len(),
        state.stack().len(),
    );
}

/// A brain that times its answers.
struct Timed {
    inner: Box<dyn SeatBrain>,
    spent: Spent,
}

impl SeatBrain for Timed {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let begun = Instant::now();
        if let Some(state) = table
            .map(Engine::state)
            .filter(|_| std::env::var("ASKED").is_ok())
        {
            println!("  t{} asks {}", state.turn().number(), decision.kind.name());
        }
        if let Some(table) = table.filter(|_| std::env::var("CROWD").is_ok()) {
            tell_crowd(table);
        }
        // As at a live table an answer that is not there in time is given up.
        let halt = Halt::at(begun + GIVEN_UP);
        let answer = halt::caught(|| halt::until(halt, || self.inner.choose(decision, table)));
        let answer = answer.unwrap_or_else(|| given_up(decision));
        if let Some(state) = table.map(Engine::state).filter(|_| begun.elapsed() > SLOW) {
            let field = state.zone(mtg_engine::zones::Zone::Battlefield);
            let mut names: Vec<String> = field
                .iter()
                .filter_map(|id| Some(state.object(*id)?.card().name.clone()))
                .collect();
            names.sort_unstable();
            names.dedup();
            println!(
                "SLOW {:.1} s at turn {}: {} among {names:?}",
                begun.elapsed().as_secs_f64(),
                state.turn().number(),
                decision.kind.name()
            );
        }
        let mut spent = self.spent.lock().unwrap();
        spent.0 += begun.elapsed();
        spent.1 += 1;
        answer
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

/// A seat whose plays are printed, for `SHOW=1`: those of the pilot, and with `SHOW=2` those against it too, with what
/// they let resolve.
struct Shown {
    inner: Box<dyn SeatBrain>,
    pilot: bool,
}

impl SeatBrain for Shown {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let answer = self.inner.choose(decision, table);
        let waits = |state: &mtg_engine::GameState| {
            !self.pilot && !state.zone(mtg_engine::zones::Zone::Stack).is_empty()
        };
        let quiet = match answer {
            Answer::Priority(PriorityAction::Pass) => {
                !table.is_some_and(|table| waits(table.state()))
            }
            Answer::PayMana(_) => true,
            _ => false,
        };
        if let Some(state) = table.map(Engine::state).filter(|_| !quiet) {
            let name = |id: &mtg_core::ids::ObjectId| {
                state
                    .object(*id)
                    .map_or(String::new(), |object| object.whole_card().name.clone())
            };
            let seat = decision.player;
            let zone = |zone| state.zone(zone).iter().map(name).collect::<Vec<_>>();
            let mut said = format!("{answer:?}");
            let own = [
                mtg_engine::zones::Zone::Hand(seat),
                mtg_engine::zones::Zone::Library(seat),
                mtg_engine::zones::Zone::Battlefield,
            ];
            for id in own.into_iter().flat_map(|zone| state.zone(zone)) {
                said = said.replace(&format!("ObjectId({})", id.0), &name(id));
            }
            let lives: Vec<i32> = state.players().iter().map(|player| player.life()).collect();
            let stack = state.zone(mtg_engine::zones::Zone::Stack).iter().map(|id| {
                let source = state.source_object(*id);
                source.map_or(String::new(), |source| source.whole_card().name.clone())
            });
            let seen = mtg_testkit::brain::Seen::new(state, seat);
            let open = mtg_testkit::brain::threat::open_mana(&seen, &seen.bodies());
            if let DecisionKind::Priority(options) = &decision.kind {
                let castable: Vec<_> = options.castable.iter().map(name).collect();
                said = format!("{said:.60} of {castable:?}");
            }
            println!(
                "  t{} {lives:?} {} ({open} open) {said:.120} | stack {:?} | hand {:?}",
                state.turn().number(),
                if self.pilot { "PILOT" } else { "OTHER" },
                stack.collect::<Vec<_>>(),
                zone(mtg_engine::zones::Zone::Hand(seat))
            );
        }
        answer
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

/// The mean of `values` and half its 95% interval.
fn mean(values: &[f64]) -> (f64, f64) {
    let n = values.len().max(1) as f64;
    let mean = values.iter().sum::<f64>() / n;
    let spread = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (100.0 * mean, 196.0 * (spread / n).sqrt())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let sides = [0, 1].map(|at| config::named(&args[at]).expect("a level of `config`"));
    let number = |at: usize, other: u64| args.get(at).map_or(other, |a| a.parse().unwrap());
    let (deals, seats) = (number(2, 50), number(3, 2) as usize);
    let (first, threads) = (number(4, 2_020_000), number(5, 4));
    let mixed = std::env::var("MIXED").is_ok();
    assert!(!mixed || seats == 3, "a mixed table has three seats");
    let minutes = std::env::var("MINUTES").map_or(1e9, |m| m.parse::<f64>().unwrap());
    let next = AtomicU64::new(0);
    let spent: [Spent; 2] = Default::default();
    // Of each deal: who won, the pilot (0) or a side (1, 2), in its two games, 3 for nobody, and the turns.
    let told: Mutex<Vec<[(usize, u32); 2]>> = Mutex::new(Vec::new());
    let rooms: [Mutex<Vec<Vec<room::Turn>>>; 2] = Default::default();
    let begun = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let deal = next.fetch_add(1, Ordering::SeqCst);
                    if deal >= deals || begun.elapsed().as_secs_f64() > 60.0 * minutes {
                        break;
                    }
                    let seed = first + deal;
                    let pilot = seed as usize % seats;
                    let games = [0, 1].map(|game| {
                        let side = |seat: usize| {
                            if mixed {
                                usize::from((seat + seats - pilot) % seats != game + 1)
                            } else {
                                game
                            }
                        };
                        let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
                            .map(|seat| {
                                let player = PlayerId::from_index(seat);
                                let own = |inner| Seated {
                                    inner,
                                    windows: Windows::Live,
                                };
                                if seat == pilot {
                                    let knobs = Knobs {
                                        combos: 3.0,
                                        ..Knobs::TUNED
                                    };
                                    let settings = Settings::NORMAL.paced();
                                    let inner = Pilot::new(seed, player, settings, knobs);
                                    if std::env::var("SHOW").is_ok() && game == 0 {
                                        let inner = Box::new(own(Box::new(inner)));
                                        return Box::new(Shown { inner, pilot: true })
                                            as Box<dyn SeatBrain>;
                                    }
                                    return Box::new(Timed {
                                        inner: Box::new(own(Box::new(inner))),
                                        spent: Spent::default(),
                                    })
                                        as Box<dyn SeatBrain>;
                                }
                                let side = side(seat);
                                if std::env::var("SHOW").is_ok_and(|show| show == "2") && game == 0
                                {
                                    let inner = config::make(&sides[side], seed, player);
                                    let inner = Box::new(own(inner));
                                    return Box::new(Shown {
                                        inner,
                                        pilot: false,
                                    })
                                        as Box<dyn SeatBrain>;
                                }
                                Box::new(Timed {
                                    inner: Box::new(own(config::make(&sides[side], seed, player))),
                                    spent: Arc::clone(&spent[side]),
                                })
                            })
                            .collect();
                        let noted = room::Room::default();
                        if std::env::var("ROOM").is_ok() {
                            let watch = |inner| {
                                Box::new(room::Watching {
                                    inner,
                                    pilot: PlayerId::from_index(pilot),
                                    room: Arc::clone(&noted),
                                    deal: seed,
                                }) as Box<dyn SeatBrain>
                            };
                            brains = brains.into_iter().map(watch).collect();
                        }
                        let setup = pilot_setup(seats, seed, pilot).unwrap();
                        let options = PlayOptions {
                            max_answers: 30_000,
                            check_invariants: false,
                            time_limit: Some(Duration::from_secs(200)),
                            runaway_fails: true,
                            ..PlayOptions::default()
                        };
                        match play_brains(setup, seed, options, &mut brains) {
                            Ok(outcome) => {
                                let who = match outcome.result {
                                    GameResult::Winner(seat) if seat.index() == pilot => 0,
                                    GameResult::Winner(seat) => 1 + side(seat.index()),
                                    _ => 3,
                                };
                                if who == 0 {
                                    let turns = std::mem::take(&mut *noted.lock().unwrap());
                                    if std::env::var("ROOM").is_ok_and(|room| room == "2") {
                                        println!("seed {seed} game {game}: {:?}", turns.last());
                                    }
                                    rooms[game].lock().unwrap().push(turns);
                                }
                                (who, outcome.turns)
                            }
                            Err(failure) => {
                                println!("seed {seed}: FAILED {:?}", failure.kind);
                                (3, 0)
                            }
                        }
                    });
                    println!("seed {seed}: {games:?}");
                    told.lock().unwrap().push(games);
                }
            });
        }
    });
    let told = told.lock().unwrap();
    let share = |game: usize, who: usize| {
        let won = |deal: &[(usize, u32); 2]| f64::from(u8::from(deal[game].0 == who));
        mean(&told.iter().map(won).collect::<Vec<f64>>())
    };
    println!(
        "{} against {}, {} deals of {seats} seats, {:.0} s",
        args[0],
        args[1],
        told.len(),
        begun.elapsed().as_secs_f64()
    );
    if mixed {
        let scores: Vec<f64> = told
            .iter()
            .map(|deal| {
                let of = |who| deal.iter().filter(|(won, _)| *won == who).count() as f64;
                0.5 * (of(1) - of(2))
            })
            .collect();
        let (gain, half) = mean(&scores);
        let pilot: Vec<f64> = told
            .iter()
            .map(|deal| 0.5 * deal.iter().filter(|(won, _)| *won == 0).count() as f64)
            .collect();
        println!(
            "first side wins {gain:+.1} ± {half:.1} points more of the games than the other; pilot {:.1}%",
            mean(&pilot).0
        );
    } else {
        for (game, name) in args.iter().take(2).enumerate() {
            let (won, half) = share(game, 0);
            println!("against {name} the pilot wins {won:.1} ± {half:.1}%");
        }
        let gains: Vec<f64> = told
            .iter()
            .map(|deal| {
                let bots = |game: usize| f64::from(u8::from(matches!(deal[game].0, 1 | 2)));
                bots(0) - bots(1)
            })
            .collect();
        let (gain, half) = mean(&gains);
        println!("the first side wins {gain:+.1} ± {half:.1} points more of the games");
    }
    if std::env::var("ROOM").is_ok() {
        for (name, games) in args.iter().zip(&rooms) {
            println!("== against {name}");
            room::tell(&games.lock().unwrap());
        }
    }
    let turns: Vec<f64> = told
        .iter()
        .flatten()
        .map(|(_, turns)| f64::from(*turns) / 100.0)
        .collect();
    println!("a game takes {:.1} turns", mean(&turns).0);
    let times = [0, 1].map(|side| {
        let spent = spent[side].lock().unwrap();
        spent.0.as_secs_f64() * 1000.0 / spent.1.max(1) as f64
    });
    println!(
        "an answer takes {:.2} and {:.2} ms ({:+.1}%)",
        times[0],
        times[1],
        100.0 * (times[0] / times[1] - 1.0)
    );
}
