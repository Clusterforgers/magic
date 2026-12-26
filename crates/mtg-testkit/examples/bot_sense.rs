//! Bot games read by the detectors of `mtg_testkit::sense`: `cargo run --release -p mtg-testkit --example bot_sense --
//! <pod|duel|giant|precon> <normal|hard|veryhard> [games] [first seed] [threads]` plays the tables and prints each slip's
//! count per 100 games, by count times harm, with where to find it. `SHOW=n` lists up to n findings of each slip (3),
//! `ONLY=<slip>` lists that slip alone, `TRACE=<seed>` prints the whole game of that seed (`EVENTS=1` with its events), `SENSE=n` plays the policy
//! without the common-sense rules (`Knobs::sense`), `WITHOUT=70` without that rule alone. `precon` deals the Commander precons of the local card data
//! (`MTG_CACHE_DIR`), each once a round (`DECK=<name>/<name>` seats those in turn), and adds a line per precon; `LOG=<dir>` writes each game there as a player
//! would retell it. The seats are asked at the windows of a live table; `WINDOWS=all` asks them at
//! every priority and tells what they play where a live table does not ask.
//! Hard and Very Hard are paced (`paced_brain`), Normal untimed; `config` names other settings (`hard*0.2`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

#[allow(dead_code)]
mod config;
mod precons;

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use mtg_cards::effect::Effect;
use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::events::Event;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, GameResult};
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::rules;
use mtg_testkit::brain::threat::traits;
use mtg_testkit::brain::windows::{Seated, Windows, asked};
use mtg_testkit::brain::{Level, SeatBrain, Seen, brain, paced_brain};
use mtg_testkit::sense::decks::{Mode, table};
use mtg_testkit::sense::log::Log;
use mtg_testkit::sense::{Finding, Slip, watch_game};

/// The most answers one game takes: a long four-player game gives 3,000, one stuck in triggers has no result.
const ANSWERS: usize = 12_000;

/// The precons of the game of `seed`. `DECK=<name>/<name>` seats those named one after the other, a game each, among
/// the others.
fn dealt(seed: u64, seats: usize) -> Vec<usize> {
    let mut decks = precons::seats(seed, seats);
    let named: Vec<usize> = std::env::var("DECK").map_or_else(
        |_| Vec::new(),
        |names| {
            let at =
                |name: &str| (0..precons::count()).find(|at| precons::precon(*at).name == name);
            names.split('/').map(|name| at(name).unwrap()).collect()
        },
    );
    if !named.is_empty() {
        let turn = seed as usize;
        let chosen = named[turn % named.len()];
        if !decks.contains(&chosen) {
            decks[turn / named.len() % seats] = chosen;
        }
    }
    decks
}

/// How one seat fared in a game.
#[derive(Default, Clone)]
struct Fared {
    spells: u32,
    commanders: u32,
    /// The turn its commander was first cast.
    led: Option<u32>,
    lost: Option<u32>,
}

/// How every seat of a game fares, read from its events.
#[derive(Default)]
struct Standings {
    told: usize,
    seats: Vec<Fared>,
}

impl Standings {
    fn read(&mut self, engine: &Engine) {
        let state = engine.state();
        self.seats.resize(state.players().len(), Fared::default());
        let turn = state.turn().number();
        for event in &engine.events()[self.told..] {
            match event {
                Event::SpellCast { player, object, .. } => {
                    let seat = &mut self.seats[player.index()];
                    seat.spells += 1;
                    if Seen::new(state, *player).is_commander(*object) {
                        seat.commanders += 1;
                        seat.led.get_or_insert(turn);
                    }
                }
                Event::PlayerLost { player, .. } => self.seats[player.index()].lost = Some(turn),
                _ => {}
            }
        }
        self.told = engine.events().len();
    }
}

/// How a precon fared over its games.
#[derive(Default)]
struct Piloted {
    games: u32,
    wins: u32,
    /// Opponents outlasted.
    outlasted: u32,
    /// Games in which its commander was cast, and the sum of the rounds that took.
    led: u32,
    rounds: u32,
    spells: u32,
    turns: u32,
    slips: u32,
}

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

/// What `answer` plays at a window a live table does not ask at: its kind and the card.
fn unasked(
    engine: &Engine,
    decision: &Decision,
    answer: &Answer,
) -> Option<(&'static str, String)> {
    let Answer::Priority(play) = answer else {
        return None;
    };
    if *play == PriorityAction::Pass || asked(engine.state(), decision, Windows::Live) {
        return None;
    }
    let seen = Seen::new(engine.state(), decision.player);
    let (kind, object) = match play {
        PriorityAction::CastSpell(id) => {
            let read = traits(seen.card(*id)?);
            let kind = match () {
                () if read.permanent => "a permanent with flash",
                () if read.counter => "a counterspell",
                () if read.removal || read.wipe || read.burn => "a spell that removes",
                () if read.finds || read.draws => "a spell that finds cards",
                () => "another spell",
            };
            (kind, *id)
        }
        PriorityAction::Activate(ability) => {
            let rule = seen.card(ability.object)?.rules.get(ability.ability);
            let does = |look: &dyn Fn(&Effect) -> bool| {
                rule.is_some_and(|rule| rules::any(rule.effects(), look))
            };
            let kind = match () {
                () if rule.is_some_and(|rule| rules::gives_itself_up(rule))
                    && does(&rules::searches) =>
                {
                    "an ability that searches and is gone"
                }
                () if does(&rules::draws) => "an ability that draws",
                () if does(&rules::makes_tokens) => "an ability that makes tokens",
                () if does(&|effect| matches!(effect, Effect::PutCounters { .. })) => {
                    "an ability that adds counters"
                }
                () if does(&rules::removes) => "an ability that removes",
                () if does(&|effect| {
                    matches!(effect, Effect::LoseLife { .. } | Effect::GainLife { .. })
                }) =>
                {
                    "an ability that moves life"
                }
                () => "another ability",
            };
            (kind, ability.object)
        }
        _ => return Some(("another play", format!("{play:?}"))),
    };
    let name = seen.card(object).map_or_default(|card| card.name.clone());
    Some((kind, name))
}

/// Prints the plays of [`unasked`] per 100 of `played` games, the `shown` cards of each kind played most.
fn tell_unasked(lost: &BTreeMap<(&'static str, String), usize>, played: u64, shown: usize) {
    let mut kinds: BTreeMap<&str, Vec<(usize, &str)>> = BTreeMap::new();
    for ((kind, name), times) in lost {
        kinds.entry(kind).or_default().push((*times, name));
    }
    for (kind, mut cards) in kinds {
        cards.sort_by_key(|(times, _)| std::cmp::Reverse(*times));
        let all: usize = cards.iter().map(|(times, _)| times).sum();
        let most: Vec<String> = cards
            .iter()
            .take(shown)
            .map(|(times, name)| format!("{name} {times}"))
            .collect();
        println!(
            "unasked: {kind:<40} {:>6.1} per 100: {}",
            100.0 * all as f64 / played as f64,
            most.join(", ")
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let precon = args.first().is_some_and(|mode| mode == "precon");
    let mode = match args.first().map(String::as_str) {
        Some("duel") => Mode::Duel,
        Some("giant") => Mode::Giant,
        _ => Mode::Pod,
    };
    let changed = args.get(1).and_then(|name| config::named(name));
    let level = match args.get(1).map(String::as_str) {
        Some("hard") => Level::Hard,
        Some("veryhard") => Level::VeryHard,
        _ => Level::Normal,
    };
    let bots = args.get(1).map_or("normal", String::as_str);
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
    let log_dir = std::env::var("LOG").ok();
    let piloted: Mutex<BTreeMap<usize, Piloted>> = Mutex::new(BTreeMap::new());
    if precon {
        eprintln!("{} precons", precons::count());
    }
    let windows = std::env::var("WINDOWS").map_or(Windows::Live, |name| {
        Windows::named(&name).expect("live, bare or all")
    });
    let lost: Mutex<BTreeMap<(&'static str, String), usize>> = Mutex::new(BTreeMap::new());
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
                    knobs.without =
                        std::env::var("WITHOUT").map_or(0.0, |s| config::left_out(s.parse().unwrap()));
                    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
                        .map(|at| {
                            let seat = PlayerId::from_index(at);
                            let inner = if let Some(config) = &changed {
                                config::make(config, seed, seat)
                            } else if level != Level::Normal {
                                paced_brain(level, seed, seat)
                            } else {
                                brain(level, seed, seat, false)
                            };
                            Box::new(Seated { inner, windows }) as Box<dyn SeatBrain>
                        })
                        .collect();
                    let begun = Instant::now();
                    let setup = if precon {
                        {
                            let decks = dealt(seed, seats)
                                .into_iter()
                                .map(precons::precon)
                                .collect();
                            precons::pod(seed, decks)
                        }
                    } else {
                        table(mode, seed).unwrap()
                    };
                    let mut log = Log::default();
                    let mut standings = Standings::default();
                    let mut told = 0;
                    let watched = with_knobs(knobs, || {
                        watch_game(setup, ANSWERS, &mut brains, |e, d, a| {
                            if trace.is_some() {
                                show(e, d, a, &mut told);
                            }
                            if log_dir.is_some() {
                                log.answered(e, d, a);
                            }
                            standings.read(e);
                            if let Some(play) = unasked(e, d, a) {
                                *lost.lock().unwrap().entry(play).or_default() += 1;
                            }
                        })
                    });
                    eprintln!(
                        "seed {seed}: {:?}, turn {}, {} answers, {} slips, {:.1} s, longest turn {} answers",
                        watched.result,
                        watched.turns,
                        watched.answers,
                        watched.findings.len(),
                        begun.elapsed().as_secs_f64(),
                        watched.longest
                    );
                    if let Some(dir) = &log_dir {
                        let mut text = String::new();
                        if precon {
                            for (seat, at) in dealt(seed, seats).into_iter().enumerate() {
                                let deck = precons::precon(at);
                                text += &format!(
                                    "s{seat}: {} ({}), by hand: {}\n",
                                    deck.name,
                                    deck.code,
                                    deck.by_hand.join(", ")
                                );
                            }
                        }
                        if let Some(end) = &watched.end {
                            log.catch_up(end);
                        }
                        text += log.text();
                        text += &format!("result: {:?}\n", watched.result);
                        for found in &watched.findings {
                            text += &format!(
                                "slip T{} s{} {:?}: {}\n",
                                found.turn,
                                found.seat.index(),
                                found.slip,
                                found.note
                            );
                        }
                        std::fs::write(format!("{dir}/{seed}.log"), text).unwrap();
                    }
                    if let Some(end) = &watched.end {
                        standings.read(end);
                    }
                    if precon && watched.result.is_ok() {
                        let mut piloted = piloted.lock().unwrap();
                        for (seat, at) in dealt(seed, seats).into_iter().enumerate() {
                            let fared = &standings.seats[seat];
                            let row = piloted.entry(at).or_default();
                            let id = PlayerId::from_index(seat);
                            row.games += 1;
                            row.wins += u32::from(watched.result == Ok(GameResult::Winner(id)));
                            let end = fared.lost.unwrap_or(u32::MAX);
                            row.outlasted += standings
                                .seats
                                .iter()
                                .filter(|other| other.lost.is_some_and(|lost| lost < end))
                                .count() as u32;
                            row.led += u32::from(fared.led.is_some());
                            row.rounds += fared.led.map_or(0, |turn| turn.div_ceil(seats as u32));
                            row.spells += fared.spells;
                            row.turns += fared.lost.unwrap_or(watched.turns).div_ceil(seats as u32);
                            row.slips += watched
                                .findings
                                .iter()
                                .filter(|found| found.seat == id)
                                .count() as u32;
                        }
                    }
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
        "{mode:?} {bots}: {played} games from seed {first}, {failed} without a result, {:.1} turns each, {:.0} s",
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
    tell_unasked(&lost.lock().unwrap(), played, shown);
    let piloted = piloted.lock().unwrap();
    let mut rows: Vec<(&usize, &Piloted)> = piloted.iter().collect();
    rows.sort_by(|(_, a), (_, b)| (a.outlasted * b.games).cmp(&(b.outlasted * a.games)));
    for (at, row) in rows {
        let deck = precons::precon(*at);
        let of = |sum: u32| f64::from(sum) / f64::from(row.games);
        println!(
            "{:<34} {:<4} games {} wins {} outlasts {:.2} commander {:.0}% round {:.1} spells a round {:.2} slips {:.1} by hand {}",
            deck.name,
            deck.code,
            row.games,
            row.wins,
            of(row.outlasted),
            100.0 * of(row.led),
            f64::from(row.rounds) / f64::from(row.led.max(1)),
            f64::from(row.spells) / f64::from(row.turns.max(1)),
            of(row.slips),
            deck.by_hand.len()
        );
    }
}
