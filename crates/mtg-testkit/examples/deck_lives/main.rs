//! How each precon lives through its games: `cargo run --release -p mtg-testkit --example deck_lives -- <config> [games]
//! [first seed] [threads] <out.jsonl>` plays pods of four Commander precons (`examples/precons`, each once a round) with
//! equal bots and writes a line for every seat: the hands it was dealt and the one it kept, its lands, mana sources, mana
//! spent, hand, creatures and life at the end of each turn of its own, the life it had as its first creature came, and
//! what it held as it died. `examples/deck_lives/report.py <out.jsonl>...` reads them. The config is a name of `config`; with a
//! second one after a slash (`normal*1:with=147/normal*1`) each deal is played twice, the first config at two seats and
//! then at the two others, and the result of the match is printed. `WATCH=1` prints each answer as it is given.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

#[allow(dead_code)]
#[path = "../config/mod.rs"]
mod config;
#[allow(dead_code)]
#[path = "../precons/mod.rs"]
mod precons;

use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::decision::DecisionKind;
use mtg_engine::events::Event;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameResult, GameState};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::windows::Seated;
use mtg_testkit::brain::{SeatBrain, Seen};
use mtg_testkit::stopwatch::Stopwatch;
use serde_json::{Value, json};

/// The most answers one game takes.
const ANSWERS: usize = 12_000;

/// What is told of one seat.
#[derive(Default)]
struct Life {
    /// The hands dealt, the kept one last.
    hands: Vec<Value>,
    /// One row a turn of its own.
    turns: Vec<Value>,
    /// Mana spent and spells cast since its last row.
    spent: usize,
    spells: usize,
    /// The round of the table its first creature stood at the end of a turn, and its life then.
    guarded: Option<(u32, i32)>,
    /// Its hand and mana as it was last seen alive.
    last: Value,
    lost: Option<u32>,
}

fn hand(state: &GameState, seat: PlayerId) -> Vec<ObjectId> {
    state.zone(Zone::Hand(seat)).to_vec()
}

/// The lands of `cards`, and the mana values of the others.
fn opened(state: &GameState, cards: &[ObjectId]) -> Value {
    let of = |id: &ObjectId| state.object(*id).map(|object| object.card().clone());
    let cards: Vec<_> = cards.iter().filter_map(of).collect();
    let land = |card: &mtg_cards::CardDefinition| card.types.contains(&CardType::Land);
    let values = |kind: Option<CardType>| -> Vec<u32> {
        let mut out: Vec<u32> = cards
            .iter()
            .filter(|card| !land(card) && kind.is_none_or(|kind| card.types.contains(&kind)))
            .map(|card| card.mana_cost.as_ref().map_or(0, |cost| cost.mana_value()))
            .collect();
        out.sort_unstable();
        out
    };
    json!({
        "lands": cards.iter().filter(|card| land(card)).count(),
        "values": values(None),
        "creatures": values(Some(CardType::Creature)),
        "names": cards.iter().map(|card| card.name.clone()).collect::<Vec<_>>(),
    })
}

/// What `seat` has on the table.
fn stands(state: &GameState, seat: PlayerId) -> Value {
    let seen = Seen::new(state, seat);
    let bodies = seen.bodies();
    let own = || bodies.iter().filter(|body| body.controller == seat);

    json!({
        "lands": own().filter(|body| body.is_land()).count(),
        "sources": own().filter(|body| body.source).count(),
        "creatures": own().filter(|body| body.is_creature()).count(),
        "power": own().filter(|b| b.is_creature()).map(|b| b.power()).sum::<i32>(),
        "permanents": own().count(),
        "life": state.player(seat).map_or(0, |player| player.life()),
        "hand": state.zone(Zone::Hand(seat)).len(),
    })
}

/// Plays the deal of `seed` with `brains` and tells of each seat and who won.
fn played(seed: u64, mut brains: Vec<Box<dyn SeatBrain>>) -> (Vec<Life>, Option<usize>, u32) {
    let decks = precons::seats(seed, 4)
        .into_iter()
        .map(precons::precon)
        .collect();
    let mut engine = Engine::new(precons::pod(seed, decks)).unwrap();
    let mut lives: Vec<Life> = (0..4).map(|_| Life::default()).collect();
    let mut told = 0;
    let (mut turn, mut active) = (0, PlayerId::from_index(0));
    let show = std::env::var_os("WATCH").is_some();
    for _ in 0..ANSWERS {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let seat = decision.player.index();
        if matches!(decision.kind, DecisionKind::Mulligan(_)) {
            let state = engine.state();
            let shown = opened(state, &hand(state, decision.player));
            lives[seat].hands.push(shown);
        }
        let watch = Stopwatch::start();
        let answer = brains[seat].choose(&decision, Some(&engine));
        let taken = watch.worked();
        if show {
            let laid = engine.state().zone(Zone::Battlefield).len();
            println!("turn {turn} seat {seat} {laid} permanents, {taken:.1?}: {answer:?}");
        }
        if apply_answer(&mut engine, &decision, answer).is_err() {
            break;
        }
        let state = engine.state();
        for event in &engine.events()[told..] {
            match event {
                Event::ManaSpent { player, mana, .. } => lives[player.index()].spent += mana.len(),
                Event::SpellCast { player, .. } => lives[player.index()].spells += 1,
                Event::PlayerLost { player, .. } => {
                    lives[player.index()].lost = Some(state.turn().number());
                }
                _ => {}
            }
        }
        told = engine.events().len();
        if state.turn().number() != turn {
            for player in state.alive_players() {
                let id = player;
                let life = &mut lives[id.index()];
                let now = stands(state, id);
                if life.guarded.is_none() && now["creatures"] != 0 {
                    let left = now["life"].as_i64().unwrap() as i32;
                    life.guarded = Some((turn.div_ceil(4), left));
                }
                life.last = json!({"table": now, "hand": opened(state, &hand(state, id))});
            }
            if turn > 0 && lives[active.index()].lost.is_none() {
                let life = &mut lives[active.index()];
                let mut row = stands(state, active);
                row["spent"] = json!(std::mem::take(&mut life.spent));
                row["spells"] = json!(std::mem::take(&mut life.spells));
                row["turn"] = json!(turn);
                life.turns.push(row);
            }
            turn = state.turn().number();
            active = state.turn().active();
        }
    }
    let won = match engine.result() {
        Some(GameResult::Winner(seat)) => Some(seat.index()),
        _ => None,
    };
    (lives, won, turn)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let configs: Vec<config::Config> = args[0]
        .split('/')
        .map(|name| config::named(name).expect("a level of `config`"))
        .collect();
    let number = |at: usize, other: u64| args.get(at).map_or(other, |n| n.parse().unwrap());
    let (games, first, threads) = (number(1, 40), number(2, 2_400_000), number(3, 4));
    let out = Mutex::new(std::fs::File::create(&args[4]).unwrap());
    let sides = configs.len();
    let next = AtomicU64::new(0);
    // Won by the first config a deal: of two games, in halves where nobody won.
    let scores: Mutex<Vec<(f64, f64, f64)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let seed = first + next.fetch_add(1, Ordering::SeqCst);
                    if seed >= first + games {
                        break;
                    }
                    let (mut score, mut spent) = (0.0, [0.0f64; 2]);
                    for rotation in 0..sides {
                        let side = |seat: usize| (seat + rotation) % sides;
                        let brains = (0..4)
                            .map(|seat| {
                                let config = &configs[side(seat)];
                                let inner = config::make(config, seed, PlayerId::from_index(seat));
                                let windows = config.windows.unwrap_or_default();
                                Box::new(Seated { inner, windows }) as Box<dyn SeatBrain>
                            })
                            .collect();
                        let clock = Stopwatch::start();
                        let (lives, won, turns) = played(seed, brains);
                        spent[rotation % 2] += clock.worked().as_secs_f64();
                        score += won.map_or(0.5, |seat| if side(seat) == 0 { 1.0 } else { 0.0 });
                        let decks = precons::seats(seed, 4);
                        let mut text = String::new();
                        for (seat, life) in lives.iter().enumerate() {
                            let row = json!({
                                "seed": seed, "rotation": rotation, "side": side(seat), "seat": seat,
                                "deck": precons::precon(decks[seat]).name,
                                "won": won == Some(seat), "over": won.is_some(), "turns": turns,
                                "lost": life.lost, "hands": life.hands, "rows": life.turns,
                                "guarded": life.guarded, "last": life.last,
                            });
                            text += &format!("{row}\n");
                        }
                        out.lock().unwrap().write_all(text.as_bytes()).unwrap();
                    }
                    scores.lock().unwrap().push((score / sides as f64, spent[0], spent[1]));
                }
            });
        }
    });
    let scores = scores.lock().unwrap();
    let all = scores.len() as f64;
    let mean = scores.iter().map(|row| row.0).sum::<f64>() / all;
    let spread = scores.iter().map(|row| (row.0 - mean).powi(2)).sum::<f64>() / (all - 1.0);
    let time: f64 = scores.iter().map(|row| row.1 + row.2).sum();
    println!("{all} deals, {:.2} s a game", time / all / sides as f64);
    if sides == 2 {
        println!(
            "the first config wins {:.1} ± {:.1}% of the games",
            100.0 * mean,
            196.0 * (spread / all).sqrt()
        );
    }
}
