//! How often the combat rules change a move and what that is worth: `combat_gaps <pod|duel|cpod> [games] [first seed]
//! [threads] [worlds]` plays games of Normal without them (`sense=79`), asks at each declaration of attackers and
//! blockers what Normal with them declares, and plays both on in the same redealt worlds, a round of the table far.
//! Prints for each kind of difference how often it comes up per 100 games and its mean gain in points of the evaluation
//! with the standard error. `ONLY=<n>` plays the second brain with that rule alone.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use mtg_core::ids::PlayerId;
use mtg_engine::combat::{AttackTarget, pair_may_block};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::{Decision, Engine};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::deep::rollout_settings;
use mtg_testkit::brain::eval::Weights;
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::{Horizon, Level, Search, SeatBrain, Seen, brain};
use mtg_testkit::brain_decks::{Duel, duel_setup};
use mtg_testkit::sense::decks::{Mode, table};

fn before() -> Knobs {
    let mut knobs = Knobs::TUNED;
    knobs.sense = 79.0;
    knobs
}

/// What sets `new` apart from `old`.
fn kind(engine: &Engine, seat: PlayerId, old: &Answer, new: &Answer) -> &'static str {
    let seen = Seen::new(engine.state(), seat);
    match (old, new) {
        (Answer::DeclareAttackers(old), Answer::DeclareAttackers(new)) => {
            let more = new
                .iter()
                .filter(|(id, _)| old.iter().all(|(o, _)| o != id));
            let fewer = old
                .iter()
                .filter(|(id, _)| new.iter().all(|(o, _)| o != id));
            let (more, fewer): (Vec<_>, Vec<_>) = (more.collect(), fewer.collect());
            if more.is_empty() && fewer.is_empty() {
                return "attack: the same creatures at others";
            }
            if more.is_empty() {
                return "attack: fewer";
            }
            let evades = more.iter().any(|(id, target)| {
                let AttackTarget::Player(player) = target else {
                    return false;
                };
                let sent = seen.body(*id).unwrap();
                let walls: Vec<_> = seen
                    .bodies()
                    .into_iter()
                    .filter(|b| {
                        b.is_creature() && !b.tapped && seen.same_team(b.controller, *player)
                    })
                    .collect();
                walls
                    .iter()
                    .any(|w| sent.blockable_by(w) && !pair_may_block(engine.state(), *id, w.id))
            });
            if evades {
                "attack: more, evasion read by the rules"
            } else if !fewer.is_empty() {
                "attack: other creatures"
            } else if old.is_empty() {
                "attack: where there was none"
            } else {
                "attack: more"
            }
        }
        (Answer::DeclareBlockers(old), Answer::DeclareBlockers(new)) => {
            if new.len() > old.len() {
                "block: more"
            } else if new.len() < old.len() {
                "block: fewer"
            } else {
                "block: others"
            }
        }
        _ => "other",
    }
}

/// What `answer` leads to in the world of `key`.
fn worth(engine: &Engine, seat: PlayerId, answer: &Answer, key: u64) -> Option<f64> {
    let mut world = engine.clone();
    world.redeal(seat, key);
    let seats = Seen::new(engine.state(), seat).alive().len() as u32;
    let mut search = Search::new(seat, rollout_settings(Weights::NORMAL), key);
    search
        .play_out(world, answer.clone(), Horizon::Turns(seats.max(2)))
        .map(|(outcome, _)| outcome.score.clamp(-150.0, 150.0))
}

type Tally = BTreeMap<&'static str, (u64, u64, f64, f64)>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().cloned().unwrap_or_else(|| "pod".into());
    let number = |at: usize, default: u64| args.get(at).map_or(default, |a| a.parse().unwrap());
    let (games, first, threads) = (number(1, 20), number(2, 500_000), number(3, 4));
    let worlds = number(4, 4);
    let only: Option<f64> = std::env::var("ONLY").ok().map(|n| n.parse().unwrap());
    let next = AtomicU64::new(0);
    let all: Mutex<(Tally, u64)> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let game = next.fetch_add(1, Ordering::SeqCst);
                    if game >= games {
                        break;
                    }
                    let seed = first + game;
                    let setup = match mode.as_str() {
                        "duel" => {
                            let decks = Duel::ALL;
                            let at = seed as usize;
                            let pair = [
                                decks[at % decks.len()],
                                decks[at / decks.len() % decks.len()],
                            ];
                            duel_setup(&pair, seed, mtg_core::house::HouseRules::default()).unwrap()
                        }
                        "cpod" => mtg_testkit::commander_fuzz_setup(4, seed).unwrap(),
                        _ => table(Mode::Pod, seed).unwrap(),
                    };
                    let mut engine = Engine::new(setup).unwrap();
                    let mut brains: Vec<_> = (0..engine.state().players().len())
                        .map(|s| brain(Level::Normal, seed, PlayerId::from_index(s), false))
                        .collect();
                    let mut tally = Tally::new();
                    let mut asked = 0;
                    for _ in 0..12_000 {
                        let Some(decision) = engine.decision().cloned() else {
                            break;
                        };
                        let seat = decision.player;
                        let answer = with_knobs(before(), || {
                            brains[seat.index()].choose(&decision, Some(&engine))
                        });
                        if matters(&decision) {
                            asked += 1;
                            let mut knobs = Knobs::TUNED;
                            if let Some(rule) = only {
                                knobs.only = rule;
                            }
                            let mut other = brain(Level::Normal, seed, seat, false);
                            let new = with_knobs(knobs, || other.choose(&decision, Some(&engine)));
                            if new != answer {
                                let entry = tally.entry(kind(&engine, seat, &answer, &new));
                                let entry = entry.or_default();
                                entry.0 += 1;
                                let mut gain = 0.0;
                                let mut played = 0.0;
                                for world in 0..worlds {
                                    let key = seed ^ (world + 1).wrapping_mul(0x9E37_79B9);
                                    let pair = with_knobs(before(), || {
                                        worth(&engine, seat, &new, key)
                                            .zip(worth(&engine, seat, &answer, key))
                                    });
                                    if let Some((a, b)) = pair {
                                        gain += a - b;
                                        played += 1.0;
                                    }
                                }
                                if played > 0.0 {
                                    let mean = gain / played;
                                    entry.1 += 1;
                                    entry.2 += mean;
                                    entry.3 += mean * mean;
                                }
                            }
                        }
                        if apply_answer(&mut engine, &decision, answer).is_err() {
                            break;
                        }
                    }
                    let mut all = all.lock().unwrap();
                    all.1 += asked;
                    for (kind, (n, m, sum, squares)) in tally {
                        let held = all.0.entry(kind).or_default();
                        held.0 += n;
                        held.1 += m;
                        held.2 += sum;
                        held.3 += squares;
                    }
                }
            });
        }
    });
    let (tally, asked) = all.into_inner().unwrap();
    println!("{games} games of {mode} from {first}, {asked} declarations");
    println!("per 100 games, mean gain, worth per 100 games");
    for (kind, (n, m, sum, squares)) in tally {
        let count = m.max(1) as f64;
        let mean = sum / count;
        let error = ((squares / count - mean * mean).max(0.0) / count).sqrt();
        let rate = 100.0 * n as f64 / games as f64;
        println!(
            "{rate:7.1}  {mean:+6.2} ± {error:.2}  {:+8.0}  {kind}",
            rate * mean
        );
    }
}

/// Whether `decision` declares attackers or blockers with something to declare.
fn matters(decision: &Decision) -> bool {
    match &decision.kind {
        DecisionKind::DeclareAttackers(options) => !options.attackers.is_empty(),
        DecisionKind::DeclareBlockers(options) => !options.blockers.is_empty(),
        _ => false,
    }
}
