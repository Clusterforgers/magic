//! How true the evaluation's judgement of a table is: `cargo run --release -p mtg-testkit --example judgement -- play
//! <level> <first seed> <games> <threads> <out>` plays four-seat pods of bots of one level (`config`), three of five on the
//! tables of `bot_sense`, one of five with combo decks and one of five with tuned decks among printed ones, and writes what
//! the evaluation says of every seat at each first main phase and of the seat whose turn ends at its end step, with who
//! won, when each seat fell and what dealt the last blows. Each seat judges by what its level may know. `report.py` beside
//! this file reads the lines.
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
#[path = "../aim_watch/decks.rs"]
mod decks;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mtg_core::halt::{self, Halt};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::combat::DamageTarget;
use mtg_engine::events::Event;
use mtg_engine::format::Commander;
use mtg_engine::rng::GameRng;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameResult, GameSetup};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::combo::{self, decks::knowing};
use mtg_testkit::brain::eval::{self, Field, Weights, creature_value, facing};
use mtg_testkit::brain::knobs::{Knobs, Rule, on_trial, with_knobs};
use mtg_testkit::brain::seen::Body;
use mtg_testkit::brain::threat::danger;
use mtg_testkit::brain::windows::{Seated, Windows};
use mtg_testkit::brain::{SeatBrain, Seen, given_up};
use mtg_testkit::commander_cards::combo_setup;
use mtg_testkit::sense::decks::{Mode, table};
use mtg_testkit::stopwatch::Stopwatch;

/// The longest an answer may take, as at a live table.
const GIVEN_UP: Duration = Duration::from_secs(8);
/// The processor time a game may take.
const GAME: Duration = Duration::from_secs(120);
/// The answers and the permanents past which a game counts for nothing.
const ANSWERS: usize = 30_000;
const PERMANENTS: usize = 800;

/// The deal of `seed` and the kind of its table.
fn deal(seed: u64) -> (&'static str, GameSetup) {
    match seed % 5 {
        3 => (
            "combo",
            combo_setup(4, seed, seed.is_multiple_of(2)).unwrap(),
        ),
        4 => {
            let mut rng = GameRng::substream(seed, 9_811);
            let (tuned, printed) = (decks::tuned(), decks::alike());
            let mut seats: Vec<&decks::Deck> = [tuned, tuned, printed, printed]
                .map(|pile| &pile[rng.index(pile.len())])
                .into();
            rng.shuffle(&mut seats);
            let cards = seats.iter().map(|deck| deck.cards.clone()).collect();
            let leaders = seats.iter().map(|deck| deck.commanders.clone()).collect();
            let setup = GameSetup::new(Arc::new(Commander), seed, cards);
            ("mixed", setup.with_commanders(leaders))
        }
        _ => ("table", table(Mode::Pod, seed).unwrap()),
    }
}

/// What one seat suffered since its last turn ended.
#[derive(Default, Clone)]
struct Blows {
    /// By the turn and the seat that dealt it: damage of creatures that were there at the last note, of those that came
    /// since, damage outside combat, and the commanders' part.
    dealt: BTreeMap<(u32, usize), [i64; 4]>,
    /// Life lost without damage, by turn.
    lost: BTreeMap<u32, i64>,
    /// The combats with an attack at anyone, by turn.
    combats: BTreeMap<u32, u32>,
}

/// A table as one seat left it: who was there and how strong.
#[derive(Default, Clone)]
struct Left {
    life: i64,
    turn: u32,
    strength: BTreeMap<ObjectId, (usize, i64)>,
}

/// The game of `seed` as lines; none when nobody won it.
fn game(level: &config::Config, seed: u64, open: bool, ahead: bool) -> Option<String> {
    let (kind, setup) = deal(seed);
    let mut engine = Engine::new(setup).unwrap();
    let mut brains: Vec<Box<dyn SeatBrain>> = (0..4)
        .map(|seat| {
            let inner = config::make(level, seed, PlayerId::from_index(seat));
            let windows = Windows::Live;
            Box::new(Seated { inner, windows }) as Box<dyn SeatBrain>
        })
        .collect();
    let clock = Stopwatch::start();
    let mut lines = String::new();
    let mut noted = (0, 0);
    let mut owners: BTreeMap<ObjectId, usize> = BTreeMap::new();
    let (mut blows, mut left) = (vec![Blows::default(); 4], vec![Left::default(); 4]);
    let mut answers = 0;
    while let Some(decision) = engine.decision().cloned() {
        answers += 1;
        let state = engine.state();
        let crowd = state.zone(Zone::Battlefield).len();
        if answers > ANSWERS || crowd > PERMANENTS || clock.worked() > GAME {
            println!("seed {seed}: no result after {answers} answers, {crowd} permanents");
            return None;
        }
        for id in state.zone(Zone::Battlefield) {
            if let Some(object) = state.object(*id) {
                owners.insert(*id, object.controller().index());
            }
        }
        let turn = state.turn().number();
        let step = state.turn().step();
        let asked = state.stack().is_empty() && !engine.announcing();
        let active = state.turn().active().index();
        if asked && step == Step::Main1 && noted.0 != turn {
            noted.0 = turn;
            for seat in state.alive_players().collect::<Vec<_>>() {
                judge(&mut lines, 'm', level.knobs, &engine, seat, open, ahead);
            }
        }
        if asked
            && step == Step::End
            && noted.1 != turn
            && state.is_alive(PlayerId::from_index(active))
        {
            noted.1 = turn;
            let seat = PlayerId::from_index(active);
            let strength = judge(&mut lines, 'e', level.knobs, &engine, seat, open, ahead);
            blows[active] = Blows::default();
            let life = i64::from(state.player(seat).unwrap().life());
            left[active] = Left {
                life,
                turn,
                strength,
            };
        }
        let mark = engine.events().len();
        let halt = Halt::at(Instant::now() + GIVEN_UP);
        let brain = &mut brains[decision.player.index()];
        let answer = halt::caught(|| halt::until(halt, || brain.choose(&decision, Some(&engine))));
        let answer = answer.unwrap_or_else(|| given_up(&decision));
        apply_answer(&mut engine, &decision, answer).unwrap();
        let (mut turn, mut fights) = (
            turn,
            matches!(step, Step::CombatDamage | Step::FirstStrikeDamage),
        );
        for event in &engine.events()[mark.min(engine.events().len())..] {
            match event {
                Event::TurnBegan { number, .. } => turn = *number,
                Event::StepBegan { step } => {
                    fights = matches!(step, Step::CombatDamage | Step::FirstStrikeDamage);
                }
                Event::AttackersDeclared { attackers, .. } if !attackers.is_empty() => {
                    for blows in &mut blows {
                        *blows.combats.entry(turn).or_default() += 1;
                    }
                }
                Event::DamageDealt {
                    source,
                    target: DamageTarget::Player(hurt),
                    amount,
                    ..
                } => {
                    let by = (owners.get(source).copied())
                        .or_else(|| Some(engine.state().object(*source)?.controller().index()));
                    let (by, hurt) = (by.unwrap_or(9), hurt.index());
                    let dealt = blows[hurt].dealt.entry((turn, by)).or_default();
                    let amount = i64::from(*amount);
                    let was = left[hurt].strength.get(source).filter(|_| fights);
                    match was {
                        Some((_, strength)) => {
                            dealt[0] += amount.min(*strength);
                            dealt[1] += (amount - strength).max(0);
                        }
                        None if fights => dealt[3] += amount,
                        None => dealt[2] += amount,
                    }
                }
                Event::LifeLost { player, amount } => {
                    *blows[player.index()].lost.entry(turn).or_default() += i64::from(*amount);
                }
                Event::PlayerLost { player, reason } => {
                    let seat = player.index();
                    let (blows, left) = (&blows[seat], &left[seat]);
                    let dealt: Vec<String> = (blows.dealt.iter())
                        .map(|((turn, by), d)| {
                            format!("[{turn},{by},{},{},{},{}]", d[0], d[1], d[2], d[3])
                        })
                        .collect();
                    let lost: Vec<String> = blows
                        .lost
                        .iter()
                        .map(|(t, n)| format!("[{t},{n}]"))
                        .collect();
                    let reason = format!("{reason:?}").replace('"', "");
                    let combats = blows.combats.get(&turn).copied().unwrap_or(0);
                    writeln!(
                        lines,
                        "{{\"note\":\"f\",\"seat\":{seat},\"turn\":{turn},\"by\":{},\"reason\":\"{reason}\",\"life\":{},\"since\":{},\"dealt\":[{}],\"lost\":[{}],\"combats\":{combats}}}",
                        engine.state().turn().active().index(),
                        left.life,
                        left.turn,
                        dealt.join(","),
                        lost.join(","),
                    )
                    .unwrap();
                }
                _ => {}
            }
        }
    }
    let Some(GameResult::Winner(winner)) = engine.result() else {
        return None;
    };
    let turns = engine.state().turn().number();
    Some(format!(
        "{{\"note\":\"g\",\"seed\":{seed},\"kind\":\"{kind}\",\"winner\":{},\"turns\":{turns},\"secs\":{:.1}}}\n{lines}",
        winner.index(),
        clock.worked().as_secs_f64()
    ))
}

/// Writes what `seat` reads of the table; the strength of every creature of the others.
fn judge(
    lines: &mut String,
    note: char,
    knobs: Knobs,
    engine: &Engine,
    seat: PlayerId,
    open: bool,
    ahead: bool,
) -> BTreeMap<ObjectId, (usize, i64)> {
    let state = engine.state();
    let seen = Seen::new(state, seat);
    with_knobs(knobs, || {
        knowing(
            &seen,
            |_| open,
            || {
                facing(&seen, ahead, || {
                    let bodies = seen.bodies();
                    let terms = eval::terms(&seen);
                    let breach = Knobs {
                        trial: knobs.trial | on_trial(Rule::Breach as u32),
                        ..knobs
                    };
                    let feared = with_knobs(breach, || eval::terms(&seen).threats);
                    let weights = Weights::NORMAL;
                    let field = Field::new(&seen, &bodies);
                    let own = seen.team_of(seat);
                    let mut foes: Vec<String> = Vec::new();
                    // The standings come by team.
                    let mut others = seen.opponents();
                    others.sort_by_key(|foe| seen.team_of(*foe));
                    let deadly = terms.threats.iter().zip(&feared);
                    for ((foe, standing), (threat, feared)) in
                        others.into_iter().zip(&terms.others).zip(deadly)
                    {
                        let team = seen.team_of(foe);
                        let of = |body: &&Body| body.controller == foe;
                        let power: i32 = (bodies.iter().filter(of))
                            .filter(|body| {
                                body.is_creature() && !body.cant_attack && !body.keys.defender
                            })
                            .map(Body::strength)
                            .sum();
                        foes.push(format!(
                            "[{},{},{},{},{},{:.1},{:.1},{:.3},{},{},{},{}]",
                            foe.index(),
                            seen.life(foe),
                            field.pressure(team, own),
                            u8::from(threat.against_lethal),
                            power,
                            danger(&seen, foe, &bodies),
                            standing.score(&weights),
                            combo::near(&seen, foe, &bodies).chance(),
                            seen.hand_size(foe),
                            (bodies.iter().filter(of))
                                .filter(|body| body.source)
                                .count(),
                            field.pressure(own, team),
                            u8::from(feared.against_lethal),
                        ));
                    }
                    let walls = (bodies.iter())
                        .filter(|b| b.controller == seat && b.is_creature() && !b.cant_block)
                        .filter(|b| !b.tapped)
                        .count();
                    let worth: f64 = (bodies.iter())
                        .filter(|b| b.controller == seat && b.is_creature())
                        .map(creature_value)
                        .sum();
                    let turn = state.turn();
                    writeln!(
                    lines,
                    "{{\"note\":\"{note}\",\"turn\":{},\"active\":{},\"seat\":{},\"life\":{},\"eval\":{:.2},\"own\":{:.1},\"danger\":{:.2},\"near\":{:.3},\"hand\":{},\"held\":{:.1},\"walls\":{walls},\"worth\":{worth:.1},\"foes\":[{}]}}",
                    turn.number(),
                    turn.active().index(),
                    seat.index(),
                    seen.life(seat),
                    terms.score(&weights),
                    terms.own.score(&weights),
                    danger(&seen, seat, &bodies),
                    combo::near(&seen, seat, &bodies).chance(),
                    seen.hand_size(seat),
                    terms.held,
                    foes.join(",")
                )
                .unwrap();
                    (bodies.iter())
                        .filter(|body| body.controller != seat && body.is_creature())
                        .map(|body| {
                            let strikes = if body.keys.double_strike { 2 } else { 1 };
                            let strength = i64::from(body.strength().max(0)) * strikes;
                            (body.id, (body.controller.index(), strength))
                        })
                        .collect()
                })
            },
        )
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [mode, level, first, games, threads, out] = &args[..] else {
        panic!("play <level> <first seed> <games> <threads> <out>");
    };
    assert_eq!(mode, "play");
    let config = config::named(level).expect("a level by its share, as normal*1");
    // Hard and Very Hard know every deck list.
    let ahead = !level.starts_with("normal");
    let (first, games): (u64, u64) = (first.parse().unwrap(), games.parse().unwrap());
    let next = AtomicU64::new(first);
    let file = Mutex::new(std::io::BufWriter::new(std::fs::File::create(out).unwrap()));
    let begun = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads.parse::<usize>().unwrap() {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::SeqCst);
                    if seed >= first + games {
                        break;
                    }
                    if let Some(lines) = game(&config, seed, ahead, ahead) {
                        file.lock().unwrap().write_all(lines.as_bytes()).unwrap();
                    }
                }
            });
        }
    });
    println!(
        "{games} games of {level} in {} s",
        begun.elapsed().as_secs()
    );
}
