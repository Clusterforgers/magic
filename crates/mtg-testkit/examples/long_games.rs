//! Where the time of a long game goes: `cargo run --release -p mtg-testkit --example long_games -- <duel|pod|giant>
//! <config> <config> <rotation> <seconds> <seed>...` plays the deals of `bot_tournament` (modes `duels`, `tables` and
//! `giant`) the way it does, the first config at the seats the rotation gives it, and prints for each round the
//! processor time of the seats' thoughts, of the engine and of the invariants, the answers and the table. `SLOW=<ms>`
//! names each thought over so many milliseconds (1,000), `SHOW=<turn>` what stands on the table at the end of that turn.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::collections::BTreeMap;
use std::time::Duration;

use mtg_core::halt;
use mtg_core::ids::PlayerId;
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::zones::Zone;
use mtg_testkit::InvariantChecker;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::SeatBrain;
use mtg_testkit::brain::windows::Seated;
use mtg_testkit::harness::CROWDED_TABLE;
use mtg_testkit::overlooked::show::words;
use mtg_testkit::sense::decks::{Mode, table};
use mtg_testkit::stopwatch::Stopwatch;

#[allow(dead_code)]
#[path = "config/mod.rs"]
mod config;

/// What a stretch of a game took.
#[derive(Default, Clone, Copy)]
struct Spent {
    thought: Duration,
    engine: Duration,
    checks: Duration,
    answers: usize,
}

/// What stands on the table, by seat, the commonest names first.
fn board(engine: &Engine) -> String {
    let state = engine.state();
    let mut by: BTreeMap<(usize, String), usize> = BTreeMap::new();
    for id in state.zone(Zone::Battlefield) {
        if let Some(object) = state.object(*id) {
            *by.entry((object.controller().index(), object.card().name.clone()))
                .or_default() += 1;
        }
    }
    let mut text = String::new();
    for player in state.players() {
        let seat = player.id().index();
        let mut held: Vec<(usize, &str)> = by
            .iter()
            .filter(|((at, _), _)| *at == seat)
            .map(|((_, name), n)| (*n, name.as_str()))
            .collect();
        held.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        let held: Vec<String> = held.iter().map(|(n, name)| format!("{n} {name}")).collect();
        text += &format!(
            "  seat {seat} life {} hand {} library {}: {}\n",
            player.life(),
            state.zone(Zone::Hand(player.id())).len(),
            state.zone(Zone::Library(player.id())).len(),
            held.join(", ")
        );
    }
    text
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args[0].as_str() {
        "pod" => Mode::Pod,
        "giant" => Mode::Giant,
        "duel" => Mode::Duel,
        other => panic!("unknown mode {other}"),
    };
    let configs = [&args[1], &args[2]].map(|name| config::named(name).unwrap());
    let rotation: usize = args[3].parse().unwrap();
    let most = Duration::from_secs(args[4].parse().unwrap());
    let number =
        |name: &str, usual: u64| std::env::var(name).map_or(usual, |value| value.parse().unwrap());
    let slow = Duration::from_millis(number("SLOW", 1_000));
    let shown = number("SHOW", 0);
    for seed in &args[5..] {
        let seed: u64 = seed.parse().unwrap();
        let setup = table(mode, seed).unwrap();
        let mut checker = InvariantChecker::new(&setup)
            .unwrap()
            .with_full_check_every(25);
        let mut engine = Engine::new(setup).unwrap();
        checker.observe_engine(&engine).unwrap();
        let mut brains: Vec<Box<dyn SeatBrain>> = (0..engine.state().players().len())
            .map(|seat| {
                let strong = match mode {
                    Mode::Giant => seat / 2 == rotation % 2,
                    _ => seat % 2 == rotation % 2,
                };
                let config = &configs[usize::from(!strong)];
                let inner = config::make(config, seed, PlayerId::from_index(seat));
                let windows = config.windows.unwrap_or_default();
                Box::new(Seated { inner, windows }) as Box<dyn SeatBrain>
            })
            .collect();
        let game = Stopwatch::start();
        let (mut all, mut turn) = (Spent::default(), Spent::default());
        let (mut longest, mut work) = (Duration::ZERO, 0);
        let mut now = engine.state().turn().number();
        while let Some(decision) = engine.decision().cloned() {
            if game.worked() > most {
                break;
            }
            let state = engine.state();
            let crowded = matches!(decision.kind, DecisionKind::Priority(_))
                && state.zone(Zone::Battlefield).len() > CROWDED_TABLE;
            let (clock, before) = (Stopwatch::start(), halt::spent());
            let answer = if crowded {
                Answer::Priority(PriorityAction::Pass)
            } else {
                brains[decision.player.index()].choose(&decision, Some(&engine))
            };
            let took = clock.worked();
            turn.thought += took;
            longest = longest.max(took);
            work = work.max(halt::spent() - before);
            if took > slow {
                let text = words(&engine, &answer);
                let text: String = text.chars().take(160).collect();
                println!(
                    "  {took:.1?} turn {now} {:?} seat {} {} with {} permanents, {} on the stack: {text}",
                    state.turn().step(),
                    decision.player.index(),
                    decision.kind.name(),
                    state.zone(Zone::Battlefield).len(),
                    state.stack().len(),
                );
            }
            let clock = Stopwatch::start();
            apply_answer(&mut engine, &decision, answer).unwrap();
            turn.engine += clock.worked();
            let clock = Stopwatch::start();
            checker.observe_engine(&engine).unwrap();
            turn.checks += clock.worked();
            turn.answers += 1;
            let next = engine.state().turn().number();
            if next != now || engine.decision().is_none() {
                let state = engine.state();
                let lives: Vec<i32> = state.players().iter().map(|p| p.life()).collect();
                println!(
                    "turn {now}: thought {:.1?}, engine {:.1?}, checks {:.1?}, {} answers, {} permanents, life {lives:?}",
                    turn.thought,
                    turn.engine,
                    turn.checks,
                    turn.answers,
                    state.zone(Zone::Battlefield).len(),
                );
                if u64::from(now) == shown {
                    print!("{}", board(&engine));
                }
                all.thought += turn.thought;
                all.engine += turn.engine;
                all.checks += turn.checks;
                all.answers += turn.answers;
                (now, turn) = (next, Spent::default());
            }
        }
        println!(
            "== seed {seed}: {:?} after {} answers and {now} turns; thought {:.1?} (longest {longest:.1?}, most work {work}), engine {:.1?}, checks {:.1?}; the turn under way {:.1?}, {} answers",
            engine.result(),
            all.answers,
            all.thought,
            all.engine,
            all.checks,
            turn.thought + turn.engine + turn.checks,
            turn.answers,
        );
        print!("{}", board(&engine));
    }
}
