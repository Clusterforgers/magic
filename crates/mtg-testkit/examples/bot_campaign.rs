//! Plays seeded Commander bot games under every invariant and lists each fault with its seed (`docs/testing.md`,
//! Campaigns): `bot_campaign <seats> <first seed> [--games N] [--minutes M] [--slow MS] [--game-secs S]`. A fault is a
//! broken invariant, a panic, a game the watchdog stops, an answer over the slow limit (processor time) or memory a game does not give
//! back. A line names each game before it starts, so a run that ends at its memory limit shows its seed.
#![allow(clippy::print_stdout, clippy::unwrap_used)]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::zones::Zone;
use mtg_testkit::RandomBot;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::harness::{CROWDED_TABLE, PlayOptions, bots_for};
use mtg_testkit::invariants::InvariantChecker;
use mtg_testkit::watchdog::Watchdog;
use mtg_testkit::windows::{Mode, SeatWindows, Windows};

/// The longest text of one fault in the list.
const SHOWN: usize = 3_000;
/// Growth of the resident memory over one game that counts as a fault.
const GROWTH_MB: u64 = 400;

/// The limits a game plays under.
#[derive(Clone, Copy)]
struct Limits {
    slow: Duration,
    game: Duration,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let named = |name: &str, default: u64| {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|at| args.get(at + 1))
            .map_or(default, |value| value.parse().unwrap())
    };
    let seats: usize = args[0].parse().unwrap();
    let first: u64 = args[1].parse().unwrap();
    let games = named("--games", u64::MAX - first);
    let end = Instant::now() + Duration::from_secs(60 * named("--minutes", 9));
    let limits = Limits {
        slow: Duration::from_millis(named("--slow", 250)),
        game: Duration::from_secs(named("--game-secs", 120)),
    };
    let (mut played, mut answers) = (0u64, 0usize);
    for seed in first..first + games {
        if Instant::now() > end {
            break;
        }
        println!("game {seats} {seed}");
        let before = resident_mb();
        let given = catch_unwind(AssertUnwindSafe(|| play(seats, seed, limits)));
        match given {
            Ok(Ok(count)) => answers += count,
            Ok(Err(fault)) => report(seats, seed, "FAULT", &fault),
            Err(panic) => {
                let text = panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(ToString::to_string))
                    .unwrap_or_default();
                report(seats, seed, "PANIC", &text);
            }
        }
        let after = resident_mb();
        if after > before + GROWTH_MB {
            report(seats, seed, "MEMORY", &format!("{before} to {after} MB"));
        }
        played += 1;
    }
    println!(
        "done: {played} games of {seats} seats from seed {first}, {answers} answers, {} MB",
        resident_mb()
    );
}

/// One line for one fault.
fn report(seats: usize, seed: u64, kind: &str, text: &str) {
    let text = text.replace('\n', " | ");
    println!(
        "{kind} {seats} {seed}: {}",
        &text[..text.floor_char_boundary(SHOWN)]
    );
}

/// The resident memory of this process.
fn resident_mb() -> u64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|line| line.split_whitespace().nth(1)?.parse::<u64>().ok())
        .map_or(0, |pages| pages * 4 / 1024)
}

/// The processor time this thread has used, so other programs on the machine make no answer slow.
fn busy() -> Duration {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|line| line.split_whitespace().next()?.parse().ok())
        .map_or(Duration::ZERO, Duration::from_nanos)
}

/// Plays one game as a server table with auto-pass does, listing its slow answers; the answers given, or its fault.
fn play(seats: usize, seed: u64, limits: Limits) -> Result<usize, String> {
    let setup = mtg_testkit::commander_fuzz_setup(seats, seed).unwrap();
    let mut checker = InvariantChecker::new(&setup)
        .map_err(|fault| fault.to_string())?
        .with_full_check_every(25);
    let mut watchdog = Watchdog::for_game(seed, &setup);
    let begun = busy();
    let mut bots: Vec<RandomBot> = bots_for(seats, seed, PlayOptions::default());
    let mut engine = Engine::new(setup).map_err(|fault| fault.to_string())?;
    let mut windows = Windows::new(
        (0..seats)
            .map(|_| SeatWindows::in_mode(Mode::Off))
            .collect(),
        engine.state(),
    );
    windows.observe(engine.events());
    let pass = Answer::Priority(PriorityAction::Pass);
    let mut answers = 0;
    while let Some(decision) = engine.decision().cloned() {
        let table_passes = windows.passes(engine.state(), &decision);
        let permanents = engine.state().zone(Zone::Battlefield).len();
        let crowded =
            permanents > CROWDED_TABLE && matches!(decision.kind, DecisionKind::Priority(_));
        let answer = if table_passes || crowded {
            pass.clone()
        } else {
            bots[decision.player.index()].choose_in(&decision, engine.state())
        };
        let seat_passes = !table_passes && answer == pass;
        let top = engine
            .state()
            .stack()
            .last()
            .and_then(|id| engine.state().object(*id))
            .map(|object| object.card().name.clone());
        let started = busy();
        let events = apply_answer(&mut engine, &decision, answer.clone())
            .map_err(|fault| format!("{fault}: {answer:?} to {decision:?}"))?;
        let spent = busy().saturating_sub(started);
        if spent > limits.slow {
            let text = format!(
                "{} ms at answer {answers}, turn {}, {permanents} permanents, {} events, stack top {top:?}: {} => {answer:?}",
                spent.as_millis(),
                engine.state().turn().number(),
                events.len(),
                decision.kind.name(),
            );
            report(seats, seed, "SLOW", &text);
        }
        windows.observe(&events);
        if seat_passes {
            windows.passed(decision.player);
        }
        answers += 1;
        let state = engine.state();
        if let Some(over) = watchdog.tally(state, decision.player, decision.kind.name(), &answer) {
            return Err(over);
        }
        if busy().saturating_sub(begun) > limits.game {
            let secs = limits.game.as_secs();
            return Err(format!(
                "over {secs} s of play at answer {answers}, turn {}, {permanents} permanents",
                state.turn().number()
            ));
        }
        checker
            .observe_engine(&engine)
            .map_err(|fault| fault.to_string())?;
    }
    let state = engine.state();
    checker
        .full_check(state)
        .map_err(|fault| fault.to_string())?;
    checker
        .check_full_replay(state, engine.events())
        .map_err(|fault| fault.to_string())?;
    Ok(answers)
}
