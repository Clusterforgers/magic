//! Bot games read by the detectors of `mtg_testkit::sense`: `cargo run --release -p mtg-testkit --example bot_sense --
//! <pod|duel|giant> <normal|hard|veryhard> [games] [first seed] [threads]` plays the tables and prints each slip's
//! count per 100 games, by count times harm, with where to find it. `SHOW=n` lists up to n findings of each slip (3),
//! `ONLY=<slip>` lists that slip alone, `TRACE=<seed>` prints the whole game of that seed (`EVENTS=1` with its events), `SENSE=n` plays the policy
//! without the common-sense rules (`Knobs::sense`). Untimed but for Very Hard, which is paced (`paced_brain`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::{Level, SeatBrain, Seen, brain, paced_brain};
use mtg_testkit::sense::decks::{Mode, table};
use mtg_testkit::sense::{Finding, Slip, watch_game};

/// The most answers one game takes: a long four-player game gives 3,000, one stuck in triggers has no result.
const ANSWERS: usize = 12_000;

/// Prints an answer that is not a pass or a payment, with the board it was given on.
fn show(engine: &Engine, decision: &Decision, answer: &Answer, told: &mut usize) {
    if std::env::var("EVENTS").is_ok() {
        for event in &engine.events()[*told..] {
            println!("        {event:?}");
        }
        *told = engine.events().len();
    }
    if matches!(
        answer,
        Answer::Priority(PriorityAction::Pass) | Answer::PayMana(_)
    ) {
        return;
    }
    let state = engine.state();
    let turn = state.turn();
    let mut board = String::new();
    for player in state.players() {
        let seen = Seen::new(state, player.id());
        let mut cards: Vec<String> = Vec::new();
        let mut lands = 0;
        for body in seen.bodies().iter().filter(|b| b.controller == player.id()) {
            if body.is_land() {
                lands += 1;
                continue;
            }
            let name = &state.object(body.id).unwrap().card().name;
            let tap = if body.tapped { "T" } else { "" };
            cards.push(if body.is_creature() {
                format!("{name} {}/{}{tap}", body.power(), body.toughness())
            } else {
                format!("{name}{tap}")
            });
        }
        board += &format!(
            "\n      seat {} life {} hand {} lands {lands}: {}",
            player.id().index(),
            player.life(),
            state.zone(Zone::Hand(player.id())).len(),
            cards.join(", ")
        );
    }
    let mut shown = format!("{answer:?}");
    for object in state.objects() {
        shown = shown.replace(
            &format!("ObjectId({})", object.id().0),
            &format!("{}#{}", object.card().name, object.id().0),
        );
    }
    let asked = match &decision.kind {
        DecisionKind::ChooseCards(o) => o.text.clone(),
        DecisionKind::YesNo(o) => o.text.clone(),
        DecisionKind::ChooseOption(o) => o.text.clone(),
        _ => String::new(),
    };
    let board = if matches!(
        decision.kind,
        DecisionKind::Priority(_)
            | DecisionKind::DeclareAttackers(_)
            | DecisionKind::DeclareBlockers(_)
    ) {
        board
    } else {
        String::new()
    };
    println!(
        "t{} {:?} seat {} {} {asked}: {shown}{board}",
        turn.number(),
        turn.step(),
        decision.player.index(),
        decision.kind.name()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args.first().map(String::as_str) {
        Some("duel") => Mode::Duel,
        Some("giant") => Mode::Giant,
        _ => Mode::Pod,
    };
    let level = match args.get(1).map(String::as_str) {
        Some("hard") => Level::Hard,
        Some("veryhard") => Level::VeryHard,
        _ => Level::Normal,
    };
    let number = |at: usize, default: u64| args.get(at).map_or(default, |a| a.parse().unwrap());
    let (mut games, mut first, threads) = (number(2, 30), number(3, 1), number(4, 4));
    let trace = std::env::var("TRACE")
        .ok()
        .map(|s| s.parse::<u64>().unwrap());
    if let Some(seed) = trace {
        (games, first) = (1, seed);
    }
    let shown: usize = std::env::var("SHOW").map_or(3, |s| s.parse().unwrap());
    let only = std::env::var("ONLY").ok();
    let seats = if mode == Mode::Duel { 2 } else { 4 };
    let next = AtomicU64::new(0);
    let all: Mutex<BTreeMap<Slip, Vec<(u64, Finding)>>> = Mutex::new(BTreeMap::new());
    let ends = Mutex::new((0u64, 0u64, 0usize));
    let started = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads.min(games) {
            scope.spawn(|| {
                loop {
                    let seed = first + next.fetch_add(1, Ordering::SeqCst);
                    if seed >= first + games {
                        break;
                    }
                    let mut knobs = Knobs::TUNED;
                    knobs.sense =
                        std::env::var("SENSE").map_or(knobs.sense, |s| s.parse().unwrap());
                    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
                        .map(|at| {
                            let seat = PlayerId::from_index(at);
                            if level == Level::VeryHard {
                                paced_brain(level, seed, seat)
                            } else {
                                brain(level, seed, seat, false)
                            }
                        })
                        .collect();
                    let begun = Instant::now();
                    let setup = table(mode, seed).unwrap();
                    let mut told = 0;
                    let watched = with_knobs(knobs, || {
                        watch_game(setup, ANSWERS, &mut brains, |e, d, a| {
                            if trace.is_some() {
                                show(e, d, a, &mut told);
                            }
                        })
                    });
                    eprintln!(
                        "seed {seed}: {:?}, turn {}, {} answers, {} slips, {:.1} s",
                        watched.result,
                        watched.turns,
                        watched.answers,
                        watched.findings.len(),
                        begun.elapsed().as_secs_f64()
                    );
                    let mut ends = ends.lock().unwrap();
                    ends.0 += 1;
                    ends.2 += watched.turns as usize;
                    if let Err(fault) = &watched.result {
                        ends.1 += 1;
                        println!("seed {seed}: {fault}");
                    }
                    if trace.is_some() {
                        println!("{:?}", watched.result);
                    }
                    let mut all = all.lock().unwrap();
                    for finding in watched.findings {
                        all.entry(finding.slip).or_default().push((seed, finding));
                    }
                }
            });
        }
    });
    let (played, failed, turns) = *ends.lock().unwrap();
    println!(
        "{mode:?} {level:?}: {played} games from seed {first}, {failed} without a result, {:.1} turns each, {:.0} s",
        turns as f64 / played as f64,
        started.elapsed().as_secs_f64()
    );
    let all = all.lock().unwrap();
    let mut rows: Vec<(&Slip, &Vec<(u64, Finding)>)> = all.iter().collect();
    rows.sort_by_key(|(slip, found)| std::cmp::Reverse(slip.harm() as usize * found.len()));
    for (slip, found) in rows {
        let per = 100.0 * found.len() as f64 / played as f64;
        let name = format!("{slip:?}");
        let mut seeds: Vec<u64> = found.iter().map(|(seed, _)| *seed).collect();
        seeds.dedup();
        println!(
            "{name:<20} {per:>7.1} per 100, harm {:>2}, in {} games",
            slip.harm(),
            seeds.len()
        );
        if only.as_ref().is_some_and(|only| *only != name) {
            continue;
        }
        // Spread over the games rather than the first one's.
        let step = found.len().div_ceil(shown.max(1)).max(1);
        for (seed, finding) in found.iter().step_by(step).take(shown) {
            println!(
                "    {seed} t{} seat {}: {}",
                finding.turn,
                finding.seat.index(),
                finding.note
            );
        }
    }
}
