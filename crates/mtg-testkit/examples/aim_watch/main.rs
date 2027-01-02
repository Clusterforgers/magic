//! Whom the bots of a four-seat Commander pod go at, and whether that is who wins: `cargo run --release -p mtg-testkit
//! --example aim_watch -- play <mixed|alike> <level> <games> <first seed> <threads> <out.jsonl> [<other level>]` and
//! `... report <out.jsonl>...`.
//!
//! A `mixed` pod seats two people's decks, a printed precon and a tuned deck, and two bots with the other precons; the
//! places turn with the seed. An `alike` pod seats the three precons and an own list. All four seats are bots of
//! `<level>` (`config`), so nobody is a person to them. Every attack a seat may declare is a line: each opponent's
//! threat, blockers, life, hand, mana, board and damage taken lately, and the creatures sent at each; so is each choice
//! of a harmful target. A game ends with its winner and the order in which the seats fell.
//! With `<other level>` each deal is played twice, two seats of each level with the sides swapped, and the report adds
//! the match: the share of games `<level>` wins and of the others it outlasts. `... guest <peaceful|leading> <level>
//! <other level> <games> <first seed> <threads>` tells how the bots treat one seat ([`guest`]).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::pedantic
)]

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_engine::choose::{Target, TargetChoice};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::format::Commander;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, Event, GameResult, GameSetup, rivalry};
use mtg_testkit::brain::aim::{self, Aim};
use mtg_testkit::brain::windows::{Seated, Windows};
use mtg_testkit::brain::{SeatBrain, Seen, combat, threat};
use mtg_testkit::harness::{PlayOptions, play_brains};
use serde_json::{Value, json};

#[path = "../config/mod.rs"]
mod config;
mod decks;
mod guest;
mod report;

/// The lines of one game.
type Lines = Arc<Mutex<Vec<Value>>>;

/// A brain whose attacks and harmful targets are written down.
struct Watched {
    inner: Box<dyn SeatBrain>,
    seat: PlayerId,
    lines: Lines,
}

/// The opponents of `seat` as it reads them.
fn opponents(seen: &Seen<'_>) -> Vec<Value> {
    let field = seen.bodies();
    let by_id = combat::bodies_by_id(seen);
    let players: Vec<PlayerId> = seen
        .opponents()
        .into_iter()
        .filter(|p| seen.is_alive(*p))
        .collect();
    let state = seen.state();
    combat::aims(seen, &by_id, &players)
        .into_iter()
        .map(|aim| {
            let own = || field.iter().filter(|body| body.controller == aim.player);
            let creatures = || own().filter(|body| body.is_creature());
            json!({
                "p": aim.player.index(),
                "threat": aim.threat,
                "lean": aim.lean,
                "walls": aim.walls,
                "score": aim.score,
                "life": seen.life(aim.player),
                "hand": seen.hand_size(aim.player),
                "mana": own().filter(|body| body.is_land() || body.makes_mana).count(),
                "untapped": creatures().filter(|body| !body.tapped && !body.cant_block).count(),
                "power": creatures().map(|body| body.strength().max(0)).sum::<i32>(),
                "engines": own().map(|body| threat::engine_value(seen, body, &field)).sum::<f64>(),
                "evasion": creatures()
                    .filter(|body| body.keys.flying || body.keys.menace || body.keys.trample)
                    .map(|body| body.strength().max(0))
                    .sum::<i32>(),
                "creatures": creatures().count(),
                "others": own().filter(|body| !body.is_creature() && !body.is_land()).count(),
                "grave": state.zone(Zone::Graveyard(aim.player)).len(),
                "leader": own().any(|body| seen.is_commander(body.id)),
                "taken": rivalry::received(state, aim.player),
                "to_us": rivalry::dealt(state, aim.player, seen.seat()),
                "from_us": rivalry::dealt(state, seen.seat(), aim.player),
            })
        })
        .collect()
}

impl Watched {
    /// The line of `answer`, when it is an attack that had a choice or a harmful target.
    fn line(&self, decision: &Decision, engine: &Engine, answer: &Answer) -> Option<Value> {
        let seen = Seen::new(engine.state(), self.seat);
        let turn = engine.state().turn().number();
        match (&decision.kind, answer) {
            (DecisionKind::DeclareAttackers(options), Answer::DeclareAttackers(attack)) => {
                if options.attackers.is_empty() {
                    return None;
                }
                let mut sent = [0u32; 4];
                let mut power = [0i32; 4];
                for (id, target) in attack {
                    if let AttackTarget::Player(player) = target {
                        sent[player.index()] += 1;
                        power[player.index()] += seen.body(*id).map_or(0, |b| b.strength().max(0));
                    }
                }
                Some(
                    json!({"kind": "attack", "turn": turn, "seat": self.seat.index(),
                    "life": seen.life(self.seat), "able": options.attackers.len(),
                    "sent": sent, "power": power, "opponents": opponents(&seen)}),
                )
            }
            (DecisionKind::ChooseTargets(options), Answer::ChooseTargets(chosen)) => {
                if aim::of_options(&seen, options) != Aim::Bad {
                    return None;
                }
                let holder = |target: &Target| match target {
                    Target::Player(player) => Some(*player),
                    Target::Object(object) => seen.controller(object.id),
                };
                let hit: Vec<usize> = chosen_targets(chosen)
                    .iter()
                    .filter_map(holder)
                    .filter(|p| *p != self.seat)
                    .map(PlayerId::index)
                    .collect();
                let mut open: Vec<usize> = options
                    .legal
                    .iter()
                    .filter_map(holder)
                    .filter(|p| *p != self.seat)
                    .map(PlayerId::index)
                    .collect();
                open.sort_unstable();
                open.dedup();
                (open.len() > 1 && !hit.is_empty()).then(|| {
                    json!({"kind": "target", "turn": turn, "seat": self.seat.index(), "hit": hit, "open": open,
                        "face": matches!(chosen_targets(chosen).first(), Some(Target::Player(_))),
                        "opponents": opponents(&seen)})
                })
            }
            _ => None,
        }
    }
}

/// The targets of an answer.
fn chosen_targets(choice: &TargetChoice) -> Vec<Target> {
    match choice {
        TargetChoice::Targets(targets) => targets.clone(),
        TargetChoice::Shares(shares) => shares.iter().map(|(target, _)| *target).collect(),
        TargetChoice::Cancel | TargetChoice::Remove => Vec::new(),
    }
}

impl SeatBrain for Watched {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let answer = self.inner.choose(decision, table);
        if let Some(line) = table.and_then(|engine| self.line(decision, engine, &answer)) {
            self.lines.lock().unwrap().push(line);
        }
        answer
    }

    fn set_budget(&mut self, share: f64) {
        self.inner.set_budget(share);
    }
}

/// The decks of the pod of `seed` by seat, with what each is there: `p` the precon player, `t` the tuned one, `b` a bot.
fn pod(mixed: bool, seed: u64) -> Vec<(&'static decks::Deck, &'static str)> {
    let at = |n: u64| usize::try_from(n).unwrap();
    let (lists, tuned) = (decks::alike(), decks::tuned());
    if !mixed {
        // The places of the four lists turn, and every other round of the table they lie the other way.
        return (0..4)
            .map(|seat| {
                if (seed / 4).is_multiple_of(2) {
                    seat
                } else {
                    3 - seat
                }
            })
            .map(|seat| (&lists[(seat + at(seed % 4)) % 4], "b"))
            .collect();
    }
    let first = at(seed / 12 % 3);
    let three = [
        &lists[first],
        &lists[(first + 1) % 3],
        &lists[(first + 2) % 3],
    ];
    let tuned = &tuned[at(seed / 36 % 3)];
    // The twelve ways to seat the two people.
    let ways: Vec<(usize, usize)> = (0..4)
        .flat_map(|p| (0..4).filter(move |t| *t != p).map(move |t| (p, t)))
        .collect();
    let (p, t) = ways[at(seed % 12)];
    let mut bots = three[1..].iter();
    (0..4)
        .map(|seat| match seat {
            seat if seat == p => (three[0], "p"),
            seat if seat == t => (tuned, "t"),
            _ => (*bots.next().unwrap(), "b"),
        })
        .collect()
}

/// A level by name, at the windows of a live table.
fn brain(name: &str, seed: u64, seat: PlayerId) -> Box<dyn SeatBrain> {
    let config = config::named(name).expect("a level as <level>*<share>");
    Box::new(Seated {
        windows: config.windows.unwrap_or(Windows::Live),
        inner: config::make(&config, seed, seat),
    })
}

/// Plays the pod of `seed` with `levels` by seat and gives its lines.
fn play(mixed: bool, seed: u64, levels: &[String; 4], side: &str) -> Vec<Value> {
    let seats = pod(mixed, seed);
    let cards = seats.iter().map(|(deck, _)| deck.cards.clone()).collect();
    let leaders = seats
        .iter()
        .map(|(deck, _)| deck.commanders.clone())
        .collect();
    let mut setup = GameSetup::new(Arc::new(Commander), seed, cards).with_commanders(leaders);
    setup.validate_decks = false;
    let lines: Lines = Lines::default();
    let mut brains: Vec<Box<dyn SeatBrain>> = levels
        .iter()
        .enumerate()
        .map(|(seat, level)| {
            let seat = PlayerId::from_index(seat);
            Box::new(Watched {
                inner: brain(level, seed, seat),
                seat,
                lines: Arc::clone(&lines),
            }) as Box<dyn SeatBrain>
        })
        .collect();
    let options = PlayOptions {
        max_answers: 30_000,
        check_invariants: false,
        ..PlayOptions::default()
    };
    let started = Instant::now();
    let outcome = play_brains(setup, seed, options, &mut brains);
    let mut out = std::mem::take(&mut *lines.lock().unwrap());
    let (mut fell, mut winner, mut turn) = (Vec::new(), None, 1);
    match outcome {
        Ok(outcome) => {
            for event in &outcome.events {
                match event {
                    Event::PlayerLost { player, .. } => fell.push((player.index(), turn)),
                    Event::TurnBegan { .. } => turn += 1,
                    _ => {}
                }
            }
            if let GameResult::Winner(player) = outcome.result {
                winner = Some(player.index());
            }
        }
        Err(failure) => println!("seed {seed}: FAILED {:?}", failure.kind),
    }
    let last = out
        .last()
        .and_then(|line| line["turn"].as_u64())
        .unwrap_or(0);
    out.push(json!({"kind": "game", "winner": winner, "fell": fell, "turns": turn, "last": last, "side": side,
        "roles": seats.iter().map(|(_, role)| *role).collect::<Vec<_>>(),
        "decks": seats.iter().map(|(deck, _)| deck.name).collect::<Vec<_>>(),
        "levels": levels, "secs": started.elapsed().as_secs_f64()}));
    for line in &mut out {
        line["seed"] = json!(seed);
        line["pod"] = json!(if mixed { "mixed" } else { "alike" });
        line["side"] = json!(side);
    }
    out
}

/// The files' lines of a run: each game is written whole as it ends.
fn run(args: &[String]) {
    let mixed = match args[0].as_str() {
        "mixed" => true,
        "alike" => false,
        other => panic!("unknown pod {other}"),
    };
    let level = args[1].clone();
    let [games, first, threads] = [2, 3, 4].map(|at| args[at].parse::<u64>().unwrap());
    let other = args.get(6).cloned();
    let file: Mutex<File> = Mutex::new(
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&args[5])
            .unwrap(),
    );
    let next = AtomicU64::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let game = next.fetch_add(1, Ordering::SeqCst);
                    if game >= games {
                        break;
                    }
                    let (seed, side) = match other {
                        Some(_) => (first + game / 2, game % 2),
                        None => (first + game, 0),
                    };
                    let levels = [0, 1, 2, 3].map(|seat: u64| match &other {
                        // Two seats next to each other or across, by the seed, so that both sides follow both.
                        Some(other) if (sides(seed, seat) + side) % 2 == 1 => other.clone(),
                        _ => level.clone(),
                    });
                    let lines = play(mixed, seed, &levels, if side == 0 { "a" } else { "b" });
                    let mut text = String::new();
                    for line in lines {
                        text.push_str(&line.to_string());
                        text.push('\n');
                    }
                    file.lock().unwrap().write_all(text.as_bytes()).unwrap();
                }
            });
        }
    });
}

/// The side of `seat` in the deal of `seed`: two seats each, in one of the three ways to part a table.
fn sides(seed: u64, seat: u64) -> u64 {
    match seed / 12 % 3 {
        0 => seat % 2,
        1 => seat / 2,
        _ => seat.div_ceil(2) % 2,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("play") => run(&args[1..]),
        Some("guest") => guest::run(&args[1..]),
        Some("report") => report::print(&args[1..]),
        _ => panic!("play, guest or report"),
    }
}
