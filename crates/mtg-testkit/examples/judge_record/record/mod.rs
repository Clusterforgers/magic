//! Whole Commander games of bots as protocols: the tables, the games and their words.
#![allow(clippy::unwrap_used, clippy::expect_used)]

pub mod decks;
mod drawn;
pub mod lists;
mod plain;
mod third;
pub mod words;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use mtg_core::house::HouseRules;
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
pub use third::house_rules;
use words::Scribe;

/// The seed of game `n` is this and `n`.
const SEEDS: u64 = 7_300;

/// One game to play.
pub struct Table {
    /// Its number, which its seed and the seat that draws come from.
    pub number: usize,
    /// The deck of each seat.
    pub decks: Vec<Deck>,
    /// The teams, for a Two-Headed Giant.
    pub house: HouseRules,
    /// Whether one seat draws some of its plays at random.
    pub draws: bool,
}

/// The games `1..=last` of the judged rounds.
pub fn rounds(last: usize) -> Vec<Table> {
    decks::tables(last)
        .into_iter()
        .zip(1..)
        .map(|(decks, number)| Table {
            number,
            decks,
            house: house_rules(number),
            draws: number > decks::FIRST_ROUND,
        })
        .collect()
}

/// The games `1..=last` between the decks `lists`, `seats` at a table.
pub fn of_lists(lists: &[Deck], seats: usize, last: usize) -> Vec<Table> {
    lists::tables(lists, seats, last)
        .into_iter()
        .zip(1..)
        .map(|(decks, number)| Table {
            number,
            decks,
            house: HouseRules::default(),
            draws: true,
        })
        .collect()
}

/// A game of each of `kinds` between the decks `lists`, numbered from `first` on. A Two-Headed Giant without four decks
/// has no teams.
pub fn of_kinds(lists: &[Deck], kinds: &[lists::Kind], first: usize) -> Vec<Table> {
    let seats: Vec<usize> = kinds.iter().map(|kind| kind.seats()).collect();
    lists::dealt(lists, &seats)
        .into_iter()
        .zip(kinds)
        .zip(first..)
        .map(|((decks, kind), number)| Table {
            number,
            house: third::teams(*kind == lists::Kind::Giant && decks.len() == decks::SEATS),
            decks,
            draws: true,
        })
        .collect()
}

/// The decks of a game as lines: its number, whether a seat draws, the deck's name, its commanders and its cards, with
/// a count before a card held more than once.
pub fn table_lines(table: &Table) -> String {
    let mut lines = String::new();
    for deck in &table.decks {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for name in &deck.cards {
            *counts.entry(name).or_default() += 1;
        }
        let cards: Vec<String> = counts
            .iter()
            .map(|(name, count)| match count {
                1 => (*name).to_owned(),
                count => format!("{count}× {name}"),
            })
            .collect();
        writeln!(
            lines,
            "{}\t{}\t{}\t{}\t{}",
            table.number,
            table.draws,
            deck.name,
            deck.commanders.join("|"),
            cards.join("|")
        )
        .unwrap();
    }
    lines
}

/// A game as it was written.
pub struct Record {
    /// What happened, step by step.
    pub protocol: String,
    /// The printed text of every card seen outside a library.
    pub cards: String,
    /// How the game ended.
    pub end: String,
    /// Events, abilities and questions the record had no words for.
    pub gaps: BTreeSet<String>,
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
        by_hand.sort();
        by_hand.dedup();
        if !by_hand.is_empty() {
            let names: Vec<&str> = by_hand.into_iter().map(String::as_str).collect();
            writeln!(
                head,
                "  (not played automatically, or only in part: {})",
                names.join(", ")
            )
            .unwrap();
        }
        for note in &deck.notes {
            writeln!(head, "  ({note})").unwrap();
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

/// Plays a game up to the end of turn `turns` and gives its record.
#[expect(
    clippy::too_many_lines,
    reason = "one loop over the decisions of a game"
)]
pub fn play(game: &Table, turns: u32, level: Level) -> Record {
    let (n, table) = (game.number, game.decks.as_slice());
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
        .with_house_rules(game.house.clone())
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
    let mut draws = game.draws.then(|| {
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
            end = format!(
                "stopped after turn {turns}, the most this record plays, with no winner yet"
            );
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
        let turn = engine.state().turn().number();
        let words = engine
            .result()
            .map_or_else(|| "no result".to_owned(), words::result);
        end = format!("{words} on turn {turn}");
    }
    let gaps = scribe.gaps();
    let (protocol, names) = scribe.finish(&end);
    Record {
        protocol,
        cards: texts(names),
        end,
        gaps,
    }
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
