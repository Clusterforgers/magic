//! Plays whole Commander games of bots and writes each as a protocol a judge can read (`docs/testing.md`,
//! Judged games): `judge_record <folder> [first] [last] [--turns N] [--level easy|normal|hard]`. For each game it writes
//! `game-<n>.md` (what happened, step by step, with what changed on the table) and `cards-<n>.md` (the printed text of
//! every card that left a library). `--decks` prints the tables and plays nothing. Games 1 to 24 are the first round's,
//! 25 to 72 the second's with decks of one kind each, 73 to 120 the third's: eight duels, eight Two-Headed Giants and
//! pods of precon-shaped decks. From game 25 on one seat (the game's number modulo the seats) draws some of its plays.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::expect_used)]

mod decks;
mod drawn;
mod third;
mod words;

use std::collections::HashSet;
use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::format::Commander;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, GameSetup};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::harness::CROWDED_TABLE;
use mtg_testkit::windows::asks;

use decks::Deck;
use drawn::{Chosen, Drawn};
use words::Scribe;

/// The seed of game `n` is this and `n`.
const SEEDS: u64 = 7_300;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let named = |name: &str| {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|at| args.get(at + 1))
            .cloned()
    };
    let plain: Vec<&String> = args
        .iter()
        .take_while(|arg| !arg.starts_with("--"))
        .collect();
    let number =
        |at: usize, default: usize| plain.get(at).map_or(default, |text| text.parse().unwrap());
    let (first, last) = (number(1, 1), number(2, 24));
    let tables = decks::tables(last);
    if args.iter().any(|arg| arg == "--decks") {
        let mut seen = HashSet::new();
        for (at, table) in tables.iter().enumerate() {
            for deck in table {
                let fresh = decks::fresh(deck, &seen);
                seen.extend(deck.commanders.iter().chain(&deck.cards).cloned());
                println!(
                    "{}\t{}\t{}\treplaced {}\tunseen {fresh}",
                    at + 1,
                    deck.name,
                    deck.commanders.join(" + "),
                    deck.replaced.len()
                );
                assert_eq!(
                    deck.commanders.len() + deck.cards.len(),
                    100,
                    "{}",
                    deck.name
                );
            }
        }
        return;
    }
    let turns = named("--turns").map_or(u32::MAX, |text| text.parse().unwrap());
    let level = match named("--level").as_deref() {
        Some("easy") => Level::Easy,
        Some("hard") => Level::Hard,
        _ => Level::Normal,
    };
    let folder = Path::new(plain[0]);
    std::fs::create_dir_all(folder).unwrap();
    let next = AtomicUsize::new(first);
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let game = next.fetch_add(1, Ordering::Relaxed);
                    if game > last {
                        break;
                    }
                    let started = Instant::now();
                    let (protocol, cards, end) = play(game, &tables[game - 1], turns, level);
                    let lines = protocol.lines().count();
                    println!(
                        "game {game}: {end}, {lines} lines, {} s",
                        started.elapsed().as_secs()
                    );
                    std::fs::write(folder.join(format!("game-{game:02}.md")), protocol).unwrap();
                    std::fs::write(folder.join(format!("cards-{game:02}.md")), cards).unwrap();
                }
            });
        }
    });
}

/// The first lines of a protocol: who plays which deck.
fn opening(n: usize, seed: u64, table: &[Deck]) -> String {
    let mut head = format!("# Game {n} (seed {seed})\n\n");
    for (seat, deck) in table.iter().enumerate() {
        writeln!(
            head,
            "- P{seat}: {} — commander {}",
            deck.name,
            deck.commanders.join(" and ")
        )
        .unwrap();
        let mut by_hand: Vec<&String> = deck
            .commanders
            .iter()
            .chain(&deck.cards)
            .filter(|name| decks::by_hand(name))
            .collect();
        by_hand.dedup();
        if !by_hand.is_empty() {
            writeln!(head, "  (played by hand in part: {by_hand:?})").unwrap();
        }
        if !deck.replaced.is_empty() {
            writeln!(head, "  (replaced: {})", deck.replaced.join(", ")).unwrap();
        }
    }
    head
}

/// The printed text of each card of `names`.
fn texts(names: impl IntoIterator<Item = String>) -> String {
    let mut texts = String::new();
    for name in names {
        if let Some(fact) = decks::facts().get(&name.to_lowercase()) {
            writeln!(texts, "## {}\n", fact.text).unwrap();
        }
    }
    texts
}

/// Plays game `n` and gives its protocol, the texts of its cards and how it ended.
fn play(n: usize, table: &[Deck], turns: u32, level: Level) -> (String, String, String) {
    let seed = SEEDS + n as u64;
    let cards = table
        .iter()
        .map(|deck| deck.cards.iter().map(|name| decks::card(name)).collect())
        .collect();
    let commanders = table
        .iter()
        .map(|deck| {
            deck.commanders
                .iter()
                .map(|name| decks::card(name))
                .collect()
        })
        .collect();
    let mut setup = GameSetup::new(Arc::new(Commander), seed, cards)
        .with_commanders(commanders)
        .with_house_rules(third::house_rules(n))
        .with_conjurable(decks::conjurable(table));
    setup.validate_decks = false;
    let mut brains: Vec<_> = (0..table.len())
        .map(|seat| {
            brain(
                level,
                seed * 8 + seat as u64,
                PlayerId::from_index(seat),
                false,
            )
        })
        .collect();
    let mut head = opening(n, seed, table);
    if setup.house_rules.teams.is_some() {
        head.push_str("- Two-Headed Giant: P0 and P1 against P2 and P3 (CR 810)\n");
    } else if table.len() == 2 {
        head.push_str("- A duel of two players (CR 103.8a)\n");
    }
    let mut draws = (n > decks::FIRST_ROUND).then(|| {
        let seat = n % table.len();
        writeln!(
            head,
            "- P{seat} draws one decision in six at random (marked DRAWN)"
        )
        .unwrap();
        Drawn::new(seed, PlayerId::from_index(seat))
    });
    let mut engine = Engine::new(setup).unwrap();
    let mut scribe = Scribe::new(head);
    scribe.events(&engine, engine.events());
    let mut end = String::new();
    while let Some(decision) = engine.decision().cloned() {
        if engine.state().turn().number() > turns {
            end = format!("stopped after turn {turns}");
            break;
        }
        // A fault that stops the engine ends the protocol with its words.
        let step = catch_unwind(AssertUnwindSafe(|| {
            let brain = &mut brains[decision.player.index()];
            let mut bots = || answer_to(&engine, &decision, brain);
            let mut chosen = match &mut draws {
                Some(draws) if !crowded(&engine) => draws.answer(&decision, engine.state(), bots),
                _ => Chosen::by_bot(bots()),
            };
            if chosen.drawn {
                scribe.drawn(&engine, &decision, &chosen.answer);
                // A drawn answer the engine refuses is told, and the bot's stands.
                if let Err(error) =
                    apply_answer(&mut engine.clone(), &decision, chosen.answer.clone())
                {
                    scribe.refused_draw(&error.to_string());
                    chosen = Chosen::by_bot(answer_to(&engine, &decision, brain));
                }
            }
            let answer = chosen.answer;
            scribe.decision(&engine, &decision, &answer);
            apply_answer(&mut engine, &decision, answer.clone())
                .map(|events| scribe.events(&engine, &events))
                .map_err(|error| format!("REFUSED ANSWER {error}: {answer:?}"))
        }));
        let words = step.unwrap_or_else(|panic| {
            let text = panic.downcast_ref::<String>().cloned().unwrap_or_default();
            Err(format!("PANIC {}", &text[..text.floor_char_boundary(300)]))
        });
        if let Err(words) = words {
            end = words;
            break;
        }
    }
    if end.is_empty() {
        end = format!(
            "{:?} on turn {}",
            engine.result(),
            engine.state().turn().number()
        );
    }
    let (protocol, names) = scribe.finish(&end);
    (protocol, texts(names), end)
}

/// Whether the table is too full to grow.
fn crowded(engine: &Engine) -> bool {
    engine.state().zone(Zone::Battlefield).len() > CROWDED_TABLE
}

/// What the seat's bot answers, passes at windows a live table passes for it, and at a table too full to grow.
fn answer_to(
    engine: &Engine,
    decision: &Decision,
    brain: &mut Box<dyn mtg_testkit::brain::SeatBrain>,
) -> Answer {
    let state = engine.state();
    let full = matches!(decision.kind, DecisionKind::Priority(_)) && crowded(engine);
    if full || !asks(state, decision) {
        Answer::Priority(PriorityAction::Pass)
    } else {
        brain.choose(decision, Some(engine))
    }
}
