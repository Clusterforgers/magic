//! Goal: at a table of three to six seats the pace tells nobody which of the others could not act, though they wait side by side. Every seat holds an instant it can cast or one it cannot afford, and a player thinks as long as the table would have waited for the seat, so two games that differ in one hidden card must be the same game to everyone else: the same messages, word for word, at the same millisecond. That holds for every hand of every seat beside every hand of the others, at an attack and over a spell, for people and the server's bots mixed, in teams, and for a seat in Full Control, whose question at every window shows no more than its hand does. With the dwell switched off the same comparison finds the difference, and a play made ahead of its turn is seen when the seat holds priority and not before.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{Taped, game_id, kind, ms, passive, roomy, seat, without_turn_time};
use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::house::HouseRules;
use mtg_core::mana::ManaCost;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{Answer, Decision, DecisionKind, Engine, GameSetup};
use mtg_protocol::{ClientMessage, FullControlMode, ServerMessage};
use mtg_server::bots::{
    BOT_DELAY, BotBrain, BotLevel, BotPace, BotSeat, Thinkers, spawn_bot_seat_with,
};
use mtg_server::registry::Removal;
use mtg_server::{Dwell, GameConfig, GameHandle, MemoryStore, Pace, spawn_game_with};
use mtg_testkit::brain::SeatBrain;
use mtg_testkit::cards::{free_creature, gain_life, giant, instant};
use mtg_testkit::{Scenario, ready};
use rstest::rstest;
use serde_json::Value;
use tokio::sync::{mpsc::Receiver, watch};
use tokio::time::Instant;

/// How long seat 0 takes over an answer that is no pass (its attack, its spell, the payment).
const OPENING: Duration = Duration::from_millis(300);

/// Where the hands are hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Window {
    /// Seat 0 attacks: the declare attackers and declare blockers steps, a round of the table each.
    Attack,
    /// The declare attackers step alone.
    FirstStep,
    /// Seat 0 casts a spell in its main phase: a round over the stack.
    Spell,
}

/// A table whose hidden hands are still open.
#[derive(Debug, Clone)]
struct Table {
    window: Window,
    seats: usize,
    teams: Option<Teams>,
    /// The seats in Full Control.
    control: Vec<usize>,
    /// The seats the server's bots play.
    bots: Vec<usize>,
    dwell: Dwell,
}

impl Table {
    fn new(window: Window, seats: usize) -> Table {
        Table {
            window,
            seats,
            teams: None,
            control: Vec::new(),
            bots: Vec::new(),
            dwell: Dwell::DEFAULT.seeded(5),
        }
    }

    /// The game in which the seats of the bit set `able` hold an instant they can cast and the others one they cannot.
    fn setup(&self, able: usize) -> GameSetup {
        let mut scenario = Scenario::new(self.seats).seed(11).house_rules(HouseRules {
            teams: self.teams.clone(),
            ..HouseRules::default()
        });
        scenario = match self.window {
            Window::Attack | Window::FirstStep => scenario
                .at(2, 0, Step::DeclareAttackers)
                .battlefield(0, [ready(free_creature("Raider", 2, 2))]),
            Window::Spell => scenario.at(2, 0, Step::Main1).hand(0, [Arc::new(balm())]),
        };
        for n in 0..self.seats {
            scenario = scenario.library(n, vec![giant(); 30]);
            // Seat 0 casts over the stack, in plain sight: it holds no secret there.
            if self.holders().contains(&n) {
                let cost = if able & (1 << n) == 0 { 5 } else { 0 };
                scenario = scenario.hand(n, [instant("Trick", cost, &[])]);
            }
        }
        scenario.setup().unwrap()
    }

    /// Whether `viewer` sees the hand of `holder`: its own or a teammate's.
    fn shows(&self, holder: usize, viewer: usize) -> bool {
        let team = |n: usize| self.teams.as_ref().map(|teams| teams.seats[n]);
        holder == viewer || (team(holder).is_some() && team(holder) == team(viewer))
    }

    /// The seats whose hand is hidden.
    fn holders(&self) -> std::ops::Range<usize> {
        usize::from(self.window == Window::Spell)..self.seats
    }
}

/// The spell seat 0 casts: it gains three life.
fn balm() -> CardDefinition {
    CardDefinition::new("Balm")
        .with_type(CardType::Instant)
        .with_mana_cost(ManaCost::default())
        .with_rules(Ability::Spell {
            targets: Vec::new(),
            effects: vec![gain_life(3)],
        })
}

/// Attacks the first opponent, casts the spell named "Balm" and passes otherwise.
fn opening(decision: &Decision) -> Answer {
    match &decision.kind {
        DecisionKind::DeclareAttackers(options) => Answer::DeclareAttackers(
            options
                .attackers
                .iter()
                .map(|attacker| {
                    let first = attacker.defenders.first().copied();
                    let foe = first.unwrap_or(AttackTarget::Player(seat(1)));
                    (attacker.object, foe)
                })
                .collect(),
        ),
        DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
        _ => passive(decision),
    }
}

/// A bot of the server that lets everything go.
struct Passing;

impl SeatBrain for Passing {
    fn choose(&mut self, decision: &Decision, _: Option<&Engine>) -> Answer {
        passive(decision)
    }
}

/// Everything a seat was sent with when it came, and what its player does about it: a pass takes as long as the wait
/// the table drew for the seat at that window, and the n-th question has the n-th wait.
fn person(
    mut inbox: Receiver<ServerMessage>,
    handle: GameHandle,
    seat_no: usize,
    waits: Vec<Duration>,
    since: Instant,
    casts: bool,
) -> Arc<Mutex<Vec<Taped>>> {
    let tape = Arc::new(Mutex::new(Vec::new()));
    let writer = Arc::clone(&tape);
    tokio::spawn(async move {
        let (mut windows, mut last, mut cast) = (0, None, !casts);
        while let Some(message) = inbox.recv().await {
            if let ServerMessage::Decision { id, decision, .. } = &message
                && last != Some(*id)
            {
                last = Some(*id);
                let mut answer = opening(decision);
                let mut pause = OPENING;
                if let DecisionKind::Priority(options) = &decision.kind {
                    pause = waits[windows % waits.len()];
                    windows += 1;
                    if !cast && let Some(spell) = options.castable.first() {
                        cast = true;
                        answer = Answer::Priority(PriorityAction::CastSpell(*spell));
                    }
                }
                let (handle, decision) = (handle.clone(), *id);
                tokio::spawn(async move {
                    tokio::time::sleep(pause).await;
                    let _ = handle
                        .send(seat(seat_no), ClientMessage::Answer { decision, answer })
                        .await;
                });
            }
            writer.lock().unwrap().push((since.elapsed(), message));
        }
    });
    tape
}

/// What every seat was sent, with the millisecond it came, up to the batch that ends the hidden windows.
type Told = Vec<Vec<(u64, ServerMessage)>>;

/// Plays `table` with the hands of `able` until its hidden windows are over.
async fn play(table: &Table, able: usize) -> Told {
    let since = Instant::now();
    let config = GameConfig {
        pace: Pace {
            dwell: table.dwell,
            ..Pace::default()
        },
        ..roomy()
    };
    let setup = table.setup(able);
    let handle = spawn_game_with(game_id(1), setup, MemoryStore::new(), config).unwrap();
    let mut tapes = Vec::new();
    let (_open, removed) = watch::channel(Removal::Dropped);
    for n in 0..table.seats {
        if table.bots.contains(&n) {
            let bot = BotSeat {
                seat: seat(n),
                level: BotLevel::Easy,
            };
            let brain = BotBrain::new(1, seat(n), BotLevel::Easy)
                .with_pauses(table.dwell)
                .with_brain(Box::new(Passing));
            let pace = BotPace {
                delay: BOT_DELAY,
                thinkers: Thinkers::new(4),
            };
            spawn_bot_seat_with(handle.clone(), bot, 1, brain, pace, removed.clone());
            continue;
        }
        let inbox = handle.join(seat(n)).await.unwrap();
        let mut waits = table.dwell.waits(seat(n), 40);
        if waits.is_empty() {
            waits.push(Duration::from_millis(400));
        }
        let casts = n == 0 && table.window == Window::Spell;
        tapes.push((n, person(inbox, handle.clone(), n, waits, since, casts)));
        if table.control.contains(&n) {
            let mode = FullControlMode::Held;
            let held = ClientMessage::FullControl { mode };
            handle.send(seat(n), held).await.unwrap();
        }
    }
    for (n, _) in &tapes {
        handle.send(seat(*n), ClientMessage::Ready).await.unwrap();
    }
    let mut told: Told = vec![Vec::new(); table.seats];
    for (n, tape) in &tapes {
        loop {
            if let Some(heard) = cut(table.window, &tape.lock().unwrap()) {
                told[*n] = heard;
                break;
            }
            assert!(since.elapsed() < Duration::from_mins(2), "the table stands");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
    told
}

/// `heard` from the first batch on, as far as the passes that leave the hidden windows: what the closing batch holds
/// beyond them is in plain sight. `None` while that batch has not come.
fn cut(window: Window, heard: &[Taped]) -> Option<Vec<(u64, ServerMessage)>> {
    let mut inside = false;
    let mut kept = Vec::new();
    for (at, message) in heard {
        let mut message = without_turn_time(message.clone());
        let mut over = false;
        match &mut message {
            ServerMessage::Lobby { .. } => continue,
            ServerMessage::Events(batch) => {
                let step = batch.table.turn.step;
                // Where nobody can act the turns run on to the next attack.
                let hidden = batch.table.turn.number == 2
                    && match window {
                        Window::Attack => {
                            matches!(step, Step::DeclareAttackers | Step::DeclareBlockers)
                        }
                        Window::FirstStep => step == Step::DeclareAttackers,
                        Window::Spell => batch.table.stack.count > 0,
                    };
                let told = serde_json::to_string(&batch.events).unwrap();
                inside |=
                    hidden || told.contains("SpellCast") || told.contains("AttackersDeclared");
                over = inside && !hidden;
                if over {
                    let passes = batch.events.iter().take_while(|event| {
                        let event = serde_json::to_value(event).unwrap();
                        !event["Public"]["PriorityPassed"].is_null()
                    });
                    let passes = passes.cloned().collect();
                    batch.events = passes;
                }
            }
            _ => {}
        }
        if over {
            // The passes and their moment; the view shows the game after them.
            let ServerMessage::Events(batch) = message else {
                return None;
            };
            kept.push((ms(*at), ServerMessage::Yielding { until: None }));
            let count = batch.events.len() as u64;
            kept.push((count, ServerMessage::Yielding { until: None }));
            return Some(kept);
        }
        kept.push((ms(*at), message));
    }
    None
}

/// Where two JSON values first differ, and the two values there.
fn json_difference(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) => a
            .iter()
            .find_map(|(key, value)| json_difference(&format!("{path}.{key}"), value, &b[key])),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a
            .iter()
            .zip(b)
            .enumerate()
            .find_map(|(n, (a, b))| json_difference(&format!("{path}.{n}"), a, b)),
        _ if a == b => None,
        _ => Some(format!("{path}: {a:.200} against {b:.200}")),
    }
}

/// How the first message that differs between two seats' tapes differs.
fn first_difference(a: &[(u64, ServerMessage)], b: &[(u64, ServerMessage)]) -> Option<String> {
    let at = (0..a.len().max(b.len())).find(|at| a.get(*at) != b.get(*at))?;
    let json = |tape: &[(u64, ServerMessage)]| {
        tape.get(at).map_or(Value::Null, |(ms, message)| {
            serde_json::json!({ "ms": ms, "is": kind(message), "message": message })
        })
    };
    json_difference(&format!("message {at}"), &json(a), &json(b))
}

/// Every way in which somebody could tell what another seat holds: a pair of games that differ in the hand of `holder`
/// alone and that a third seat is told apart, over every hand of the others. Empty when nobody can.
async fn tells(table: &Table) -> Vec<String> {
    let hidden: usize = table.holders().map(|n| 1 << n).sum();
    let mut games = Vec::new();
    for able in 0..1_usize << table.seats {
        let played = able & !hidden == 0;
        games.push(if played {
            play(table, able).await
        } else {
            Vec::new()
        });
    }
    let mut found = Vec::new();
    for holder in table.holders() {
        let card = 1 << holder;
        for able in (0..games.len()).filter(|able| able & card == 0 && able & !hidden == 0) {
            let (without, with) = (&games[able], &games[able | card]);
            for viewer in (0..table.seats).filter(|viewer| !table.shows(holder, *viewer)) {
                if let Some(how) = first_difference(&with[viewer], &without[viewer]) {
                    found.push(format!(
                        "able {able:b}: seat {viewer} can tell what seat {holder} holds, {how}"
                    ));
                }
            }
        }
    }
    found
}

#[rstest]
#[tokio::test(start_paused = true)]
async fn nobody_can_tell_which_seat_could_not_act(
    #[values(Window::Attack, Window::Spell)] window: Window,
    #[values(3, 4, 5, 6)] seats: usize,
) {
    let table = Table::new(window, seats);
    assert_eq!(tells(&table).await, Vec::<String>::new());
}

#[rstest]
#[case::the_first_seat(3, &[0])]
#[case::a_later_seat(4, &[2])]
#[case::the_last_seat(5, &[4])]
#[case::two_seats(5, &[1, 3])]
#[tokio::test(start_paused = true)]
async fn a_seat_in_full_control_tells_nothing_and_is_told_nothing(
    #[values(Window::Attack, Window::Spell)] window: Window,
    #[case] seats: usize,
    #[case] control: &[usize],
) {
    let mut table = Table::new(window, seats);
    if window == Window::Spell && control.contains(&0) {
        // Seat 0 holds no secret over its own spell.
        return;
    }
    table.control = control.to_vec();
    assert_eq!(tells(&table).await, Vec::<String>::new());

    // Full Control itself does not show either: the same hands without it are the same game to the others.
    let without = Table::new(window, seats);
    let last = (1 << seats) - 1;
    let hidden = last & !usize::from(window == Window::Spell);
    for able in [0, hidden] {
        let (held, plain) = (play(&table, able).await, play(&without, able).await);
        for viewer in (0..seats).filter(|viewer| !control.contains(viewer)) {
            assert_eq!(first_difference(&held[viewer], &plain[viewer]), None);
        }
    }
}

#[rstest]
#[case::one_bot(3, &[1])]
#[case::two_bots(4, &[1, 3])]
#[case::all_but_one(4, &[1, 2, 3])]
#[case::half_of_six(6, &[1, 2, 5])]
#[tokio::test(start_paused = true)]
async fn bots_and_people_at_one_table_tell_nothing(
    #[values(Window::FirstStep, Window::Spell)] window: Window,
    #[case] seats: usize,
    #[case] bots: &[usize],
) {
    let mut table = Table::new(window, seats);
    table.bots = bots.to_vec();
    assert_eq!(tells(&table).await, Vec::<String>::new());
}

#[rstest]
#[case::two_v_two(TeamMode::Teams, 2, 2)]
#[case::giant(TeamMode::TwoHeadedGiant, 2, 2)]
#[case::three_pairs(TeamMode::Teams, 3, 2)]
#[tokio::test(start_paused = true)]
async fn teams_tell_nothing(
    #[values(Window::Attack, Window::Spell)] window: Window,
    #[case] mode: TeamMode,
    #[case] teams: u32,
    #[case] size: u32,
) {
    let mut table = Table::new(window, (teams * size) as usize);
    table.teams = Some(Teams::even(mode, teams, size));
    assert_eq!(tells(&table).await, Vec::<String>::new());
}

#[rstest]
#[tokio::test(start_paused = true)]
async fn with_the_dwell_switched_off_the_same_comparison_finds_the_tell(
    #[values(Window::Attack, Window::Spell)] window: Window,
    #[values(3, 4)] seats: usize,
) {
    let mut table = Table::new(window, seats);
    table.dwell = Dwell::OFF;
    assert_ne!(tells(&table).await, Vec::<String>::new());
}
