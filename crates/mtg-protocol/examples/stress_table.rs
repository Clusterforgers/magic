//! Times what a server computes for a game on crowded boards (`mtg_testkit::stress`): every answer, the batch and the
//! view of every viewer, what asks a decision, a forecast, a message, a catch-up and a restore, with the slowest of
//! each and the memory at the end (`docs/performance.md`, Crowded boards).
//!
//! `cargo run --release -p mtg-protocol --example stress_table [board|all] [size] [answers] [seats]`: a board of
//! `Board::ALL` by name, permanents a seat (200), answers (60) and seats (4). Run it under `ulimit -v 12000000`.
//! `BOTS=n` also has a Very Hard bot think about the first `n` decisions with half a second each (`think`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::{Engine, replay};
use mtg_protocol::{AskingView, StateView, project_events, project_window};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::clock::{Stop, stopping};
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::stress::Board;
use mtg_testkit::{Driver, RandomBot};

/// The time of each stage: how often, in total, and the slowest with what it was.
#[derive(Default)]
struct Times(BTreeMap<&'static str, (usize, Duration, Duration, String)>);

impl Times {
    fn time<T>(&mut self, stage: &'static str, what: &str, run: impl FnOnce() -> T) -> T {
        let begun = Instant::now();
        let value = run();
        let took = begun.elapsed();
        let entry = self.0.entry(stage).or_default();
        entry.0 += 1;
        entry.1 += took;
        if took > entry.2 {
            entry.2 = took;
            what.clone_into(&mut entry.3);
        }
        value
    }
}

/// The peak resident memory of this process in MB, where the system tells it.
fn peak_mb() -> usize {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            let line = status.lines().find(|line| line.starts_with("VmHWM"))?;
            line.split_whitespace().nth(1)?.parse::<usize>().ok()
        })
        .map_or(0, |kb| kb / 1024)
}

/// The answer the board is there for: cast and attack while there is something to, keep priority on the stack board.
fn wanted(board: Board, bot: &mut RandomBot, engine: &Engine) -> Answer {
    let decision = engine.decision().unwrap();
    match &decision.kind {
        DecisionKind::Priority(options) => {
            let deep = engine.state().stack().len() >= 60;
            match options.castable.first() {
                Some(card)
                    if !deep && (board == Board::Stack || engine.state().stack().is_empty()) =>
                {
                    Answer::Priority(PriorityAction::CastSpell(*card))
                }
                _ => Answer::Priority(PriorityAction::Pass),
            }
        }
        DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
        DecisionKind::ChooseReplacement(_) => Driver::passive_answer(decision),
        _ => bot.choose_in(decision, engine.state()),
    }
}

fn run(board: Board, seats: usize, size: usize, answers: usize) {
    let mut times = Times::default();
    let setup = board.setup(seats, size).unwrap();
    let mut engine = times.time("start", "", || Engine::new(setup.clone()).unwrap());
    let viewers: Vec<PlayerId> = (0..=seats).map(PlayerId::from_index).collect();
    let mut bot = RandomBot::new(3, 0);
    let (mut bytes, mut most, mut stack) = (0, 0, 0);
    let bots = std::env::var("BOTS").map_or(0, |text| text.parse().expect("a number"));
    for at in 0..answers {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        if at < bots {
            let mut thinker = brain(Level::VeryHard, 5, decision.player, true);
            times.time("think", decision.kind.name(), || {
                let stop = Stop::at(Instant::now() + Duration::from_millis(500));
                stopping(stop, || thinker.choose(&decision, Some(&engine)))
            });
        }
        let answer = times.time("choose", decision.kind.name(), || {
            wanted(board, &mut bot, &engine)
        });
        let what = format!("{} -> {}", decision.kind.name(), short(&answer));
        let before = engine.state().clone();
        let from = engine.events().len() as u64;
        let _checkpoint = times.time("checkpoint", &what, || engine.checkpoint());
        times.time("forecast", &what, || {
            let _ = engine.preview_forecast(decision.player, &answer);
            let _ = engine.preview_targets(decision.player, &answer);
        });
        let events = match times.time("answer", &what, || {
            apply_answer(&mut engine, &decision, answer.clone())
        }) {
            Ok(events) => events,
            Err(error) => {
                println!("  REFUSED {what}: {error}");
                let passive = Driver::passive_answer(&decision);
                match apply_answer(&mut engine, &decision, passive) {
                    Ok(events) => events,
                    Err(error) => {
                        println!("  STUCK at {}: {error}", decision.kind.name());
                        break;
                    }
                }
            }
        };
        let what = format!("{what} ({} events)", events.len());
        let batches = times.time("batches", &what, || {
            project_events(&before, &events, &viewers, from).unwrap()
        });
        for batch in &batches {
            let text = times.time("message", &what, || serde_json::to_string(batch).unwrap());
            bytes += text.len();
            most = most.max(text.len());
        }
        times.time("snapshot", &what, || {
            StateView::for_player(engine.state(), PlayerId::from_index(0))
        });
        if let Some(decision) = engine.decision() {
            times.time("asking", decision.kind.name(), || {
                AskingView::in_game(&engine, decision.player, decision)
            });
            let text = times.time("decision", decision.kind.name(), || {
                serde_json::to_string(decision).unwrap()
            });
            most = most.max(text.len());
        }
        stack = stack.max(engine.state().stack().len());
    }
    let log = engine.events().to_vec();
    times.time("replay", "", || replay(&setup, &log).unwrap());
    let ahead = log.len().saturating_sub(mtg_protocol::SNAPSHOT_LOG);
    times.time("catch-up log", "", || {
        let state = replay(&setup, &log[..ahead]).unwrap();
        project_window(&state, &log[ahead..], PlayerId::from_index(0)).unwrap()
    });
    let resumed = times.time("resume", "", || {
        Engine::resume(setup.clone(), log.clone()).unwrap()
    });
    assert_eq!(
        resumed.state_hash(),
        engine.state_hash(),
        "the restored game"
    );
    println!(
        "{} {seats}x{size}: {} objects, deepest stack {stack}, {} events, largest message {} KB, sent {} MB, peak {} MB",
        board.name(),
        engine.state().objects().count(),
        log.len(),
        most / 1024,
        bytes >> 20,
        peak_mb()
    );
    for (stage, (count, total, slowest, what)) in &times.0 {
        println!(
            "  {stage:<13}{count:>6} x {:>9.1?} mean {:>9.1?} max  {what}",
            *total / u32::try_from(*count).unwrap(),
            slowest
        );
    }
}

fn short(answer: &Answer) -> String {
    format!("{answer:?}").chars().take(60).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |at: usize, default: usize| {
        args.get(at)
            .map_or(default, |text| text.parse().expect("a number"))
    };
    let (size, answers, seats) = (number(1, 200), number(2, 60), number(3, 4));
    let name = args.first().map_or("all", String::as_str);
    for board in Board::ALL {
        if name == "all" || name == board.name() {
            run(board, seats, size, answers);
        }
    }
}
