//! Which known combos a bot carries out: `cargo run --release -p mtg-testkit --example combo_drill -- <level> [combos]
//! [seats] [W|E|all] [threads] [first]` lays each of the most played combos of the corpus before seat 0 (its cards where
//! it wants them, lands for it, an outlet in hand, and a bear where the combo wants something more) and lets the bot play [`TURNS`] of its own turns against seats that
//! hold lands alone. The level is a name of `config` (`normal*1:combos=1`). It prints each combo that did not win and
//! the share won by kind; `HELD=1` leaves every card in the hand that may be cast from there.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use mtg_cards::CardDefinition;
use mtg_core::color::{Color, ColorSet};
use mtg_core::ids::PlayerId;
use mtg_engine::format::Commander;
use mtg_engine::turn::Step;
use mtg_engine::{Engine, GameResult, PresetPermanent};
use mtg_testkit::Scenario;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::combo::table::{
    BATTLEFIELD, COMMAND, COMMANDER, Combo, GRAVEYARD, HAND, Kind, Table,
};
use mtg_testkit::brain::windows::{Seated, Windows};
use mtg_testkit::brain::{Level, SeatBrain, brain};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::scenario::ready;

#[allow(dead_code)]
#[path = "config/mod.rs"]
mod config;

/// The seat's own turns a combo has to win in.
const TURNS: u32 = 2;

/// The basic land of `color`.
fn basic(color: Color) -> Arc<CardDefinition> {
    match color {
        Color::White => plains(),
        Color::Blue => island(),
        Color::Black => swamp(),
        Color::Red => mountain(),
        Color::Green => forest(),
    }
}

/// The table where seat 0 has the combo; none when a card of it can lie nowhere here.
fn table(combo: &Combo, seats: usize, held: bool) -> Option<Engine> {
    let known = Table::known();
    let mut colors = ColorSet::default();
    let (mut board, mut hand, mut grave, mut leaders) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut mana = combo.mana;
    for part in &combo.parts {
        let piece = known.card(part.card)?;
        let card = card(piece.name).ok()?;
        for color in piece.identity.iter() {
            colors = colors.with(color);
        }
        let castable = part.zones & (BATTLEFIELD | HAND) != 0;
        if part.zones & (COMMAND | COMMANDER) != 0 {
            leaders.push(card);
            mana += piece.cost;
        } else if part.zones & HAND != 0 && part.zones & BATTLEFIELD == 0 || held && castable {
            hand.push(card);
            mana += piece.cost;
        } else if part.zones & BATTLEFIELD != 0 {
            board.push(ready(card));
        } else if part.zones & GRAVEYARD != 0 {
            grave.push(card);
        } else {
            // In exile, or nowhere the seat may play it from.
            return None;
        }
    }
    let colors: Vec<Color> = if colors.is_empty() {
        vec![Color::Blue]
    } else {
        colors.iter().collect()
    };
    let lands: Vec<PresetPermanent> = (0..mana.max(4) as usize + 4)
        .map(|nth| ready(basic(colors[nth % colors.len()])))
        .collect();
    if combo.kind == Kind::Endless {
        hand.push(card("Walking Ballista").ok()?);
    }
    // A combo that wants something more (a creature to copy, one that attacks) finds it.
    let more = combo
        .more
        .then(|| ready(card("Grizzly Bears").expect("a card of the corpus")));
    let mut scenario = Scenario::new(seats)
        .format(Arc::new(Commander))
        .at(9, 0, Step::Main1)
        .battlefield(0, lands.into_iter().chain(board).chain(more))
        .hand(0, hand)
        .graveyard(0, grave)
        .commanders(0, leaders);
    for seat in 0..seats {
        scenario = scenario.life(seat, 40);
        scenario = scenario.library(seat, (0..60).map(|nth| basic(Color::ALL[nth % 5])));
        if seat > 0 {
            scenario = scenario.battlefield(seat, (0..5).map(|_| ready(plains())));
        }
    }
    scenario.build().ok()
}

/// What came of a combo: whether seat 0 won, after how many answers of its own.
fn played(mut engine: Engine, own: Box<dyn SeatBrain>, seats: usize) -> (bool, usize, String) {
    let mut bots: Vec<Box<dyn SeatBrain>> = vec![own];
    bots.extend((1..seats).map(|seat| brain(Level::Normal, 7, PlayerId::from_index(seat), false)));
    let last = engine.state().turn().number() + (TURNS - 1) * seats as u32;
    let mut asked = 0;
    for _ in 0..20_000 {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        if engine.state().turn().number() > last {
            break;
        }
        let seat = decision.player.index();
        asked += usize::from(seat == 0);
        let answer = bots[seat].choose(&decision, Some(&engine));
        if std::env::var("TRACE").is_ok() && seat == 0 {
            println!(
                "  {:?} {:?} -> {answer:?}",
                engine.state().turn().step(),
                decision.kind.name()
            );
        }
        if let Err(error) = apply_answer(&mut engine, &decision, answer) {
            return (false, asked, format!("refused: {error}"));
        }
    }
    let won = matches!(engine.result(), Some(GameResult::Winner(seat)) if seat.index() == 0);
    let state = engine.state();
    let lives: Vec<i32> = state.players().iter().map(|p| p.life()).collect();
    let board = state.zone(mtg_engine::zones::Zone::Battlefield).len();
    let floating = state
        .player(PlayerId::from_index(0))
        .map_or(0, |p| p.mana().total());
    (
        won,
        asked,
        format!("life {lives:?} permanents {board} mana {floating}"),
    )
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let level = args.first().map_or("normal*1:combos=1", String::as_str);
    let config = config::named(level).expect("a level of `config`");
    let number = |at: usize, other: usize| args.get(at).map_or(other, |a| a.parse().unwrap());
    let (count, seats) = (number(1, 200), number(2, 2));
    let kinds = args.get(3).map_or("all", String::as_str);
    let (threads, first) = (number(4, 4), number(5, 0));
    let held = std::env::var("HELD").is_ok();
    let known = Table::known();
    let combos: Vec<&Combo> = known
        .combos
        .iter()
        .filter(|combo| match kinds {
            "W" => combo.kind == Kind::Wins,
            "E" => combo.kind == Kind::Endless,
            _ => combo.kind != Kind::Value,
        })
        .filter(|combo| table(combo, seats, held).is_some())
        .skip(first)
        .take(count)
        .collect();
    let next = AtomicUsize::new(0);
    let tally = Mutex::new([[0usize; 2]; 4]);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::SeqCst);
                    let Some(combo) = combos.get(at) else { break };
                    let engine = table(combo, seats, held).unwrap();
                    let bot = Box::new(Seated {
                        inner: config::make(&config, 11, PlayerId::from_index(0)),
                        windows: Windows::Live,
                    });
                    let begun = Instant::now();
                    let (won, asked, end) = played(engine, bot, seats);
                    let kind =
                        usize::from(combo.kind == Kind::Endless) * 2 + usize::from(combo.more);
                    let mut tally = tally.lock().unwrap();
                    tally[kind][0] += usize::from(won);
                    tally[kind][1] += 1;
                    let name = |part: &mtg_testkit::brain::combo::table::Part| {
                        known.card(part.card).map_or("", |card| card.name)
                    };
                    let names: Vec<&str> = combo.parts.iter().map(name).collect();
                    println!(
                        "{} {} {}{} mana {} [{}] {asked} answers {:.1}s {end}",
                        if won { "won " } else { "LOST" },
                        first + at,
                        if combo.kind == Kind::Wins { "W" } else { "E" },
                        if combo.more { "+" } else { "" },
                        combo.mana,
                        names.join(" + "),
                        begun.elapsed().as_secs_f64()
                    );
                }
            });
        }
    });
    let tally = tally.lock().unwrap();
    for (name, [won, all]) in ["wins", "wins, with more", "endless", "endless, with more"]
        .iter()
        .zip(*tally)
    {
        println!("{name}: {won} of {all}");
    }
}
