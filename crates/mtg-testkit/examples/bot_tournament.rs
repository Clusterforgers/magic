//! Seeded tournaments between bot levels on the duel decks: `cargo run --release -p mtg-testkit --example
//! bot_tournament -- <strong> <weak> [games] [mode] [first seed] [threads]`, a level being `easy`, `normal`, `hard` or
//! `veryhard` (`old-<level>` for main's frozen brains, `plain-<level>` without the common-sense rules), a mode `1v1`, `2v2`, `3ffa`, `4ffa`, `pod` (four seats, two of each side, alternating), `cpod` (a pod of
//! random Commander decks), `precon` (a pod of the real Commander precons of the local card data) or `tables` (a pod of the detectors' precon lists, themed and random decks), `combos` (a pod of
//! Commander decks with known combos and tutors for them), `nocombos` (one of decks that hold none whole), `giant` (Two-Headed
//! Giant with themed Commander decks) or `duels` (two seats, the duel decks and themed Commander decks in turn). Games are untimed, so
//! each result replays with its seed (`TIMED=1` times them; `DUEL=1` seats two instead of four in `precon`, `combos` and `nocombos`). `DECKS` picks the decks: `2` (default, the creature
//! mirrors), `3` (with Izzet), `interaction` (every pairing with an interaction deck), `auras` (the Aura deck
//! against the decks that hold Auras), `tricks` (the deck of pump spells), `fleeting` (that of creatures gone by the end of the turn), `putback` (the deck with Brainstorm against each) or `all`. Each deal is played once
//! with the strong side in each seat. `SPRT=elo0,elo1` stops once a sequential probability ratio test (5% errors either
//! way) accepts either hypothesis, on the scores of the deals played both ways where there are two sides; the summary
//! gives the Elo difference with a 95% interval, over the games and over the deals, and the longest answer.
//! `MINUTES=<n>` starts no deal after so long, `CHECKED=1` checks the engine's invariants after every answer.
//! `<level>*<share>[:<setting>=<value>,...]` is a level at a share of its budget with changed settings (`config`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use config::Knobbed;
use mtg_core::halt::{self, Halt};
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::decision::Answer;
use mtg_engine::{Decision, Engine, GameResult};
use mtg_testkit::brain::windows::{Seated, Windows};
use mtg_testkit::brain::{HeuristicBot, Level, SeatBrain, Settings, brain, given_up};
use mtg_testkit::brain_decks::{Duel, duel_setup};
use mtg_testkit::harness::{FailureKind, GameFailure, PlayOptions, play_brains};
use mtg_testkit::match_stats::{Pairs, Sprt, elo, elo_interval};
use mtg_testkit::sense::decks::Mode;

#[allow(dead_code, clippy::all, clippy::pedantic)]
#[path = "legacy_brain/mod.rs"]
mod legacy;

#[allow(dead_code)]
#[path = "missed/mod.rs"]
mod missed;

#[allow(dead_code)]
#[path = "config/mod.rs"]
mod config;

#[path = "probe/mod.rs"]
mod probe;

#[allow(dead_code)]
#[path = "precons/mod.rs"]
mod precons;

/// An answer that takes longer is given up: a board that doubles with every copy has no end.
const GIVEN_UP: Duration = Duration::from_secs(20);

/// And a game that lasts longer counts as a draw, for the same reason.
const GAME: Duration = Duration::from_secs(150);

/// A brain that times its answers.
struct Timed {
    inner: Box<dyn SeatBrain>,
    stats: Arc<Mutex<(Duration, Duration, u64)>>,
}

/// A brain that prints its interesting answers with the board, when `TRACE_GAME` is set.
struct Traced {
    inner: Box<dyn SeatBrain>,
    name: &'static str,
}

impl SeatBrain for Traced {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let answer = self.inner.choose(decision, table);
        let boring = matches!(
            (&decision.kind, &answer),
            (
                mtg_engine::decision::DecisionKind::Priority(_),
                Answer::Priority(mtg_engine::decision::PriorityAction::Pass)
            ) | (_, Answer::PayMana(_))
        );
        if let Some(engine) = table
            && !boring
        {
            let state = engine.state();
            let name = |id: mtg_core::ids::ObjectId| {
                state
                    .object(id)
                    .map_or_else(|| format!("{id:?}"), |o| o.card().name.clone())
            };
            let lives: Vec<i32> = state.players().iter().map(|p| p.life()).collect();
            let board: Vec<String> = state
                .zone(mtg_engine::zones::Zone::Battlefield)
                .iter()
                .filter_map(|id| {
                    let o = state.object(*id)?;
                    let chars = mtg_engine::characteristics::characteristics(state, *id)?;
                    chars.power?;
                    Some(format!(
                        "{}:{}{}/{}{}",
                        o.controller().index(),
                        o.card().name.replace("Duel ", ""),
                        chars.power.unwrap_or(0),
                        chars.toughness.unwrap_or(0),
                        if o.permanent().is_some_and(|p| p.tapped()) {
                            "T"
                        } else {
                            ""
                        }
                    ))
                })
                .collect();
            let shown = format!("{answer:?}");
            let shown = state
                .zone(mtg_engine::zones::Zone::Battlefield)
                .iter()
                .chain(
                    state
                        .players()
                        .iter()
                        .flat_map(|p| state.zone(mtg_engine::zones::Zone::Hand(p.id())).iter()),
                )
                .fold(shown, |text, id| {
                    text.replace(&format!("ObjectId({})", id.0), &name(*id))
                });
            println!(
                "t{} {:?} {} seat{} life{lives:?} hands{:?} | {} | {shown}",
                state.turn().number(),
                state.turn().step(),
                self.name,
                decision.player.index(),
                state
                    .players()
                    .iter()
                    .map(|p| state.zone(mtg_engine::zones::Zone::Hand(p.id())).len())
                    .collect::<Vec<_>>(),
                board.join(" "),
            );
        }
        answer
    }

    fn set_budget(&mut self, share: f64) {
        self.inner.set_budget(share);
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

impl SeatBrain for Timed {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let start = Instant::now();
        // As at a live table an answer that is not there in time is given up.
        let halt = Halt::at(start + GIVEN_UP);
        let answer = halt::caught(|| halt::until(halt, || self.inner.choose(decision, table)));
        let answer = answer.unwrap_or_else(|| {
            println!("an answer is given up after {GIVEN_UP:?}");
            given_up(decision)
        });
        let took = start.elapsed();
        let mut stats = self.stats.lock().unwrap();
        stats.0 += took;
        stats.1 = stats.1.max(took);
        stats.2 += 1;
        answer
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

/// Who plays a seat: a level, the first Normal kept as a yardstick, or Hard with the settings the `EXP_*` variables
/// change, for tuning.
#[derive(Debug, Clone)]
enum Who {
    Level(Level),
    /// A level with changed settings.
    Config(Box<config::Config>),
    /// A level aiming as main does: the low-life lean, no retaliation or spread (`Knobs::archenemy` 0).
    Main(Level),
    /// A level without the common-sense rules (`Knobs::sense` 0).
    Plain(Level),
    /// Normal with the common-sense rules up to this number.
    Sense(u8),
    Baseline,
    Exp,
    /// A level of the frozen brains of the main branch before the threat model.
    Old(legacy::Level),
}

fn level(name: &str) -> Who {
    if let Some(config) = config::named(name) {
        return Who::Config(Box::new(config));
    }
    match name {
        "easy" => Who::Level(Level::Easy),
        "normal" => Who::Level(Level::Normal),
        "hard" => Who::Level(Level::Hard),
        "veryhard" => Who::Level(Level::VeryHard),
        "baseline" => Who::Baseline,
        "plain-normal" => Who::Plain(Level::Normal),
        "plain-hard" => Who::Plain(Level::Hard),
        "plain-veryhard" => Who::Plain(Level::VeryHard),
        "main-normal" => Who::Main(Level::Normal),
        "main-hard" => Who::Main(Level::Hard),
        "main-veryhard" => Who::Main(Level::VeryHard),
        "old-normal" => Who::Old(legacy::Level::Normal),
        "old-hard" => Who::Old(legacy::Level::Hard),
        "old-veryhard" => Who::Old(legacy::Level::VeryHard),
        "exp" => Who::Exp,
        other => match other.strip_prefix("sense-") {
            Some(rules) => Who::Sense(rules.parse().unwrap()),
            None => panic!("unknown level {other}"),
        },
    }
}

fn flag(name: &str, default: bool) -> bool {
    std::env::var(name).map_or(default, |v| v == "1")
}

fn number<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// `inner` with the common-sense rules up to `rules`.
fn sensible(inner: Box<dyn SeatBrain>, rules: u8) -> Box<dyn SeatBrain> {
    let mut knobs = mtg_testkit::brain::knobs::Knobs::TUNED;
    knobs.sense = f64::from(rules);
    Box::new(Knobbed { inner, knobs })
}

/// The brain of `seat` played by `who`, at the windows of a live table unless it or `WINDOWS` (`all`) says
/// otherwise.
fn make(who: &Who, seed: u64, seat: PlayerId, timed: bool) -> Box<dyn SeatBrain> {
    let own = match who {
        Who::Config(config) => config.windows,
        _ => None,
    };
    let table = std::env::var("WINDOWS").ok();
    let windows = own.or_else(|| Windows::named(&table?)).unwrap_or_default();
    Box::new(Seated {
        inner: played_by(who, seed, seat, timed),
        windows,
    })
}

/// The brain of `seat` played by `who`.
fn played_by(who: &Who, seed: u64, seat: PlayerId, timed: bool) -> Box<dyn SeatBrain> {
    match *who {
        Who::Level(level) => brain(level, seed, seat, timed),
        Who::Config(ref config) => config::make(config, seed, seat),
        Who::Main(level) => {
            let mut knobs = mtg_testkit::brain::knobs::Knobs::TUNED;
            knobs.archenemy = 0.0;
            knobs.rival = 0.0;
            knobs.spread = 0.0;
            Box::new(Knobbed {
                inner: brain(level, seed, seat, timed),
                knobs,
            })
        }
        Who::Plain(level) => sensible(brain(level, seed, seat, timed), 0),
        Who::Sense(rules) => sensible(brain(Level::Normal, seed, seat, timed), rules),
        Who::Old(level) => legacy::brain(level, seed, seat, timed),
        Who::Baseline => Box::new(HeuristicBot::new(seed, seat, Settings::BASELINE.untimed())),
        Who::Exp => {
            let base = Settings::HARD.untimed();
            let mut settings = base;
            settings.sims = number("EXP_SIMS", base.sims);
            settings.sequences = flag("EXP_SEQ", base.sequences);
            settings.targets = number("EXP_TARGETS", base.targets);
            settings.depth = number("EXP_DEPTH", base.depth);
            settings.forecasts = number("EXP_FORECASTS", base.forecasts);
            if let Ok(iterations) = std::env::var("EXP_DEEP") {
                let mut deep = mtg_testkit::brain::Deep::FULL;
                deep.time = None;
                deep.iterations = iterations.parse().unwrap();
                deep.turns = number("EXP_TURNS", deep.turns);
                deep.scale = number("EXP_SCALE", deep.scale);
                deep.explore = number("EXP_EXPLORE", deep.explore);
                deep.trust = number("EXP_TRUST", deep.trust);
                settings.deep = Some(deep);
            }
            settings.votes = number("EXP_VOTES", base.votes);
            if std::env::var("EXP_LEVEL").is_ok_and(|v| v == "veryhard")
                && std::env::var("EXP_DEEP").is_err()
            {
                settings.deep = Settings::VERY_HARD.untimed().deep;
                if let Some(deep) = &mut settings.deep {
                    deep.trust = number("EXP_TRUST", deep.trust);
                }
            }
            if let Some(deep) = &mut settings.deep {
                deep.trust = number("EXP_TRUST", deep.trust);
                deep.iterations = number("EXP_ITER", deep.iterations);
                deep.doubt = number("EXP_DOUBT", deep.doubt);
                deep.judged = flag("EXP_JUDGED", deep.judged);
                deep.scale = number("EXP_SCALE", deep.scale);
                deep.turns = number("EXP_TURNS", deep.turns);
            }
            settings.fair = flag("EXP_FAIR", base.fair);
            settings.careful = flag("EXP_CAREFUL", base.careful);
            settings.lookahead = flag("EXP_LOOKAHEAD", base.lookahead);
            settings.combat_search = flag("EXP_COMBAT", base.combat_search);
            settings.weights.defend = number("EXP_DEFEND", base.weights.defend);
            settings.weights.press = number("EXP_PRESS", base.weights.press);
            settings.weights.card = number("EXP_CARD", base.weights.card);
            settings.weights.life = number("EXP_LIFE", base.weights.life);
            settings.weights.board = number("EXP_BOARD", base.weights.board);
            if let Ok(list) = std::env::var("EXP_W") {
                let w = &mut settings.weights;
                for pair in list.split(',') {
                    let (name, value) = pair.split_once(':').unwrap();
                    let value: f64 = value.parse().unwrap();
                    match name {
                        "defend" => w.defend = value,
                        "press" => w.press = value,
                        "card" => w.card = value,
                        "life" => w.life = value,
                        "board" => w.board = value,
                        "early_source" => w.early_source = value,
                        "late_source" => w.late_source = value,
                        "held" => w.held = value,
                        "strongest" => w.strongest = value,
                        "lethal_against" => w.lethal_against = value,
                        "lethal_for" => w.lethal_for = value,
                        "power" => w.power = value,
                        "evasion" => w.evasion = value,
                        other => panic!("unknown weight {other}"),
                    }
                }
            }
            let mut knobs = mtg_testkit::brain::knobs::Knobs::TUNED;
            if let Ok(list) = std::env::var("EXP_K") {
                for pair in list.split(',') {
                    let (name, value) = pair.split_once(':').unwrap();
                    let value: f64 = value.parse().unwrap();
                    let k = &mut knobs;
                    match name {
                        "margin" => k.margin = value,
                        "ramp" => k.ramp = value,
                        "ramp_until" => k.ramp_until = value,
                        "instant_wait" => k.instant_wait = value,
                        "flash_wait" => k.flash_wait = value,
                        "tap_out" => k.tap_out = value,
                        "reactive" => k.reactive = value,
                        "hold_base" => k.hold_base = value,
                        "hold_per_card" => k.hold_per_card = value,
                        "hold_decay" => k.hold_decay = value,
                        "wipe" => k.wipe = value,
                        "counter" => k.counter = value,
                        "removal" => k.removal = value,
                        "fog" => k.fog = value,
                        "burn" => k.burn = value,
                        "trick" => k.trick = value,
                        "trade_up" => k.trade_up = value,
                        "wall" => k.wall = value,
                        "lethal_hit" => k.lethal_hit = value,
                        "lands_wanted" => k.lands_wanted = value,
                        other => panic!("unknown knob {other}"),
                    }
                }
            }
            Box::new(Knobbed {
                inner: Box::new(HeuristicBot::new(seed, seat, settings)),
                knobs,
            })
        }
    }
}

/// Attacking power the weak side aimed at opponents by life rank (0 the highest life), non-lethal and lethal, when `AIM`
/// is set.
static AIM: Mutex<[[f64; 4]; 2]> = Mutex::new([[0.0; 4]; 2]);

/// A brain whose attack declarations add to [`AIM`].
struct Aimed {
    inner: Box<dyn SeatBrain>,
    seat: PlayerId,
}

impl SeatBrain for Aimed {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let answer = self.inner.choose(decision, table);
        if let (Answer::DeclareAttackers(attack), Some(engine)) = (&answer, table) {
            let seen = mtg_testkit::brain::Seen::new(engine.state(), self.seat);
            let mut opponents: Vec<(PlayerId, i32)> = seen
                .alive()
                .into_iter()
                .filter(|p| !seen.is_teammate(*p))
                .map(|p| (p, seen.life(p)))
                .collect();
            opponents.sort_by_key(|(_, life)| std::cmp::Reverse(*life));
            let mut aimed: Vec<(PlayerId, i32)> = Vec::new();
            for (object, target) in attack {
                if let mtg_engine::combat::AttackTarget::Player(player) = target {
                    let power = seen.body(*object).map_or(0, |b| b.power().max(0));
                    match aimed.iter_mut().find(|(p, _)| p == player) {
                        Some(entry) => entry.1 += power,
                        None => aimed.push((*player, power)),
                    }
                }
            }
            let mut stats = AIM.lock().unwrap();
            for (player, power) in aimed {
                let life = seen.life(player);
                // Ties share their ranks.
                let ranks: Vec<usize> = opponents
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, l))| *l == life)
                    .map(|(at, _)| at.min(3))
                    .collect();
                let lethal = usize::from(power >= life);
                for rank in &ranks {
                    stats[lethal][*rank] += f64::from(power) / ranks.len() as f64;
                }
            }
        }
        answer
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

/// Priority judgements of the current brains, those cut short by the budget, and those of them that still played.
static CUTS: Mutex<(u64, u64, u64)> = Mutex::new((0, 0, 0));

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let strong = level(args.first().map_or("hard", String::as_str));
    let weak = level(args.get(1).map_or("normal", String::as_str));
    let games: u64 = args.get(2).map_or(20, |a| a.parse().unwrap());
    let mode = args.get(3).cloned().unwrap_or_else(|| "1v1".into());
    let first: u64 = args.get(4).map_or(1_000, |a| a.parse().unwrap());
    let threads: u64 = args.get(5).map_or(4, |a| a.parse().unwrap());
    let timed = std::env::var("TIMED").is_ok();
    let (seats, teams) = match mode.as_str() {
        "1v1" | "duels" => (2, None),
        // The themed Commander decks of Two-Headed Giant; the setup brings its teams.
        "giant" => (4, Some(Teams::even(TeamMode::TwoHeadedGiant, 2, 2))),
        "2v2" => (4, Some(Teams::even(TeamMode::Teams, 2, 2))),
        "3ffa" => (3, None),
        "precon" if std::env::var("DUEL").is_ok() => (2, None),
        "combos" | "nocombos" if std::env::var("DUEL").is_ok() => (2, None),
        "4ffa" | "pod" | "cpod" | "tables" | "precon" | "combos" | "nocombos" => (4, None),
        other => panic!("unknown mode {other}"),
    };
    let next = AtomicU64::new(0);
    let wins = AtomicU64::new(0);
    let draws = AtomicU64::new(0);
    let played = AtomicU64::new(0);
    // Tree searches, overrides of the heuristic answer, and per game with overrides: games and points.
    let searched = Mutex::new((0u64, 0u64, 0u64, 0.0f64));
    // Deals half played, by seed, and the deals played both ways: by games won, and in a pod by who outlasts whom.
    let pairs = Mutex::new((
        std::collections::BTreeMap::<u64, f64>::new(),
        Pairs::default(),
        std::collections::BTreeMap::<u64, f64>::new(),
        Pairs::default(),
    ));
    let stop = std::sync::atomic::AtomicBool::new(false);
    let sprt: Option<Sprt> = std::env::var("SPRT").ok().map(|bounds| {
        let (low, high) = bounds.split_once(',').unwrap();
        Sprt::new(low.parse().unwrap(), high.parse().unwrap(), 0.05, 0.05)
    });
    let pairings: Vec<(Duel, Duel)> = match std::env::var("DECKS").as_deref() {
        Ok("3") => [Duel::Gruul, Duel::Orzhov, Duel::Izzet]
            .iter()
            .map(|d| (*d, *d))
            .collect(),
        Ok("auras") => Duel::AURAS.iter().map(|d| (Duel::Selesnya, *d)).collect(),
        Ok("tricks") => Duel::TRICKS.iter().map(|d| (Duel::Tricks, *d)).collect(),
        Ok("fleeting") => Duel::FLEETING
            .iter()
            .map(|d| (Duel::Fleeting, *d))
            .collect(),
        Ok("putback") => Duel::ALL.iter().map(|d| (Duel::Azorius, *d)).collect(),
        Ok("interaction") => {
            let mut pairs = Vec::new();
            for a in Duel::INTERACTION {
                for b in Duel::ALL {
                    if !pairs.contains(&(b, a)) {
                        pairs.push((a, b));
                    }
                }
            }
            pairs
        }
        Ok("all") => {
            let mut pairs = Vec::new();
            for a in Duel::ALL {
                for b in Duel::ALL {
                    if !pairs.contains(&(b, a)) {
                        pairs.push((a, b));
                    }
                }
            }
            pairs
        }
        _ => [Duel::Gruul, Duel::Orzhov]
            .iter()
            .map(|d| (*d, *d))
            .collect(),
    };
    let stats = Arc::new(Mutex::new((Duration::ZERO, Duration::ZERO, 0u64)));
    let weak_stats = Arc::new(Mutex::new((Duration::ZERO, Duration::ZERO, 0u64)));
    let started = Instant::now();
    let most = Duration::from_secs_f64(60.0 * number("MINUTES", 1e6));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let game = next.fetch_add(1, Ordering::SeqCst);
                    // A deal that is begun is played both ways.
                    let late = game.is_multiple_of(2) && started.elapsed() > most;
                    if stop.load(Ordering::SeqCst) || late {
                        break;
                    }
                    if game >= games {
                        break;
                    }
                    // Each deal is played once with the strong side in each place, so both sides get the same luck.
                    let pod = matches!(
                        mode.as_str(),
                        "pod" | "cpod" | "tables" | "precon" | "combos" | "nocombos"
                    );
                    let rotations = if pod || teams.is_some() { 2 } else { seats };
                    let seed = first + game / rotations as u64;
                    let pairing = pairings[usize::try_from(seed).unwrap() % pairings.len()];
                    let decks: Vec<Duel> = (0..seats)
                        .map(|seat| if seat % 2 == 0 { pairing.0 } else { pairing.1 })
                        .collect();
                    let duel = pairing;
                    let house = HouseRules {
                        teams: teams.clone(),
                        ..HouseRules::default()
                    };
                    // A Commander pod deals each seat a random corpus Commander deck.
                    let setup = if mode == "combos" || mode == "nocombos" {
                        let whole = mode == "combos";
                        mtg_testkit::commander_cards::combo_setup(seats, seed, whole).unwrap()
                    } else if mode == "cpod" {
                        mtg_testkit::commander_cards::commander_fuzz_setup(seats, seed).unwrap()
                    } else if mode == "precon" {
                        let decks = precons::seats(seed, seats);
                        precons::pod(seed, decks.into_iter().map(precons::precon).collect())
                    } else if matches!(mode.as_str(), "tables" | "duels" | "giant") {
                        let of = match mode.as_str() {
                            "duels" => Mode::Duel,
                            "giant" => Mode::Giant,
                            _ => Mode::Pod,
                        };
                        mtg_testkit::sense::decks::table(of, seed).unwrap()
                    } else {
                        duel_setup(&decks, seed, house).unwrap()
                    };
                    // The strong side moves round the table: a seat in free-for-all, a team in 2v2.
                    let at = usize::try_from(game).unwrap() % rotations;
                    let strong_seat = |seat: usize| match &teams {
                        Some(teams) => teams.team_of(PlayerId::from_index(seat)) as usize == at % 2,
                        // A pod seats two of each side, alternating, so equal brains score 50%.
                        None if pod => seat % 2 == at % 2,
                        None => seat == at,
                    };
                    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
                        .map(|seat| {
                            let player = PlayerId::from_index(seat);
                            if strong_seat(seat) && std::env::var("MISSED").is_ok() {
                                Box::new(missed::Missed {
                                    inner: make(&strong, seed, player, timed),
                                    seat: player,
                                }) as Box<dyn SeatBrain>
                            } else if strong_seat(seat) {
                                Box::new(Timed {
                                    inner: Box::new(probe::Probed {
                                        inner: make(&strong, seed, player, timed),
                                    }),
                                    stats: Arc::clone(&stats),
                                }) as Box<dyn SeatBrain>
                            } else {
                                let inner = Box::new(Timed {
                                    inner: make(&weak, seed, player, timed),
                                    stats: Arc::clone(&weak_stats),
                                })
                                    as Box<dyn SeatBrain>;
                                if std::env::var("AIM").is_ok() {
                                    Box::new(Aimed {
                                        inner,
                                        seat: player,
                                    })
                                } else {
                                    inner
                                }
                            }
                        })
                        .collect();
                    if std::env::var("TRACE_GAME").is_ok() {
                        brains = brains
                            .into_iter()
                            .enumerate()
                            .map(|(seat, inner)| {
                                let name = if strong_seat(seat) { "STRONG" } else { "weak" };
                                Box::new(Traced { inner, name }) as Box<dyn SeatBrain>
                            })
                            .collect();
                    }
                    let options = PlayOptions {
                        max_answers: 30_000,
                        // The campaigns check them; here they take half the time and change no result.
                        check_invariants: std::env::var("CHECKED").is_ok(),
                        ..PlayOptions::default()
                    };
                    mtg_testkit::brain::deep::reset_tally();
                    mtg_testkit::brain::priority::reset_cuts();
                    let halt = Halt::at(Instant::now() + GAME);
                    let game = || play_brains(setup, seed, options, &mut brains);
                    let outcome = halt::caught(|| halt::until(halt, game)).unwrap_or_else(|| {
                        Err(GameFailure {
                            seed,
                            kind: FailureKind::Runaway(format!("given up after {GAME:?}")),
                            events: Vec::new(),
                        })
                    });
                    let (searches, overrides) = mtg_testkit::brain::deep::tally();
                    {
                        let (judged, cut, played) = mtg_testkit::brain::priority::cuts();
                        let mut all = CUTS.lock().unwrap();
                        all.0 += judged;
                        all.1 += cut;
                        all.2 += played;
                    }
                    // In a pod: how often a seat of the strong side outlasts one of the weak side.
                    let place = outcome.as_ref().ok().filter(|_| pod).map(|outcome| {
                        let mut fell: Vec<usize> = Vec::new();
                        for event in &outcome.events {
                            if let mtg_engine::Event::PlayerLost { player, .. } = event {
                                fell.push(player.index());
                            }
                        }
                        let last =
                            |seat: usize| fell.iter().position(|p| *p == seat).unwrap_or(seats);
                        let (mut outlasted, mut met) = (0.0, 0.0);
                        for ours in (0..seats).filter(|s| strong_seat(*s)) {
                            for theirs in (0..seats).filter(|s| !strong_seat(*s)) {
                                met += 1.0;
                                outlasted += match last(ours).cmp(&last(theirs)) {
                                    std::cmp::Ordering::Greater => 1.0,
                                    std::cmp::Ordering::Equal => 0.5,
                                    std::cmp::Ordering::Less => 0.0,
                                };
                            }
                        }
                        outlasted / met
                    });
                    let verdict = match outcome.map(|o| o.result) {
                        Ok(GameResult::Winner(player)) => {
                            if strong_seat(player.index()) {
                                "win"
                            } else {
                                "loss"
                            }
                        }
                        Ok(GameResult::Team(team)) => {
                            if team as usize == at % 2 {
                                "win"
                            } else {
                                "loss"
                            }
                        }
                        Ok(_) => "draw",
                        Err(failure) => {
                            println!("seed {seed}: FAILED {:?}", failure.kind);
                            "fail"
                        }
                    };
                    match verdict {
                        "win" => {
                            wins.fetch_add(1, Ordering::SeqCst);
                        }
                        "draw" | "fail" => {
                            draws.fetch_add(1, Ordering::SeqCst);
                        }
                        _ => {}
                    }
                    {
                        let mut tally = searched.lock().unwrap();
                        tally.0 += searches;
                        tally.1 += overrides;
                        if overrides > 0 {
                            tally.2 += 1;
                            tally.3 += match verdict {
                                "win" => 1.0,
                                "loss" => 0.0,
                                _ => 0.5,
                            };
                        }
                    }
                    let done = played.fetch_add(1, Ordering::SeqCst) + 1;
                    let points = match verdict {
                        "win" => 1.0,
                        "loss" => 0.0,
                        _ => 0.5,
                    };
                    probe::game_over(points);
                    let outlasts =
                        place.map_or_default(|p| format!(", outlasts {:.0}%", 100.0 * p));
                    println!("seed {seed} {duel:?} seat {at}: {verdict}{outlasts}");
                    let deals = {
                        let mut held = pairs.lock().unwrap();
                        if let Some(place) = place {
                            match held.2.remove(&seed) {
                                Some(other) => held.3.add(0.5 * (other + place)),
                                None => {
                                    held.2.insert(seed, place);
                                }
                            }
                        }
                        if rotations == 2 {
                            match held.0.remove(&seed) {
                                Some(other) => held.1.add(0.5 * (other + points)),
                                None => {
                                    held.0.insert(seed, points);
                                }
                            }
                        }
                        if place.is_some() { held.3 } else { held.1 }
                    };
                    if let Some(sprt) = &sprt {
                        let w = wins.load(Ordering::SeqCst);
                        let d = draws.load(Ordering::SeqCst);
                        let accepted = if rotations == 2 {
                            deals.decide(sprt)
                        } else {
                            sprt.decide(w, d, done - w - d)
                        };
                        if let Some(accepted) = accepted {
                            println!(
                                "SPRT accepts {} after {done} games",
                                if accepted { "H1" } else { "H0" }
                            );
                            stop.store(true, Ordering::SeqCst);
                        }
                    }
                }
            });
        }
    });
    let wins = wins.load(Ordering::SeqCst);
    let draws = draws.load(Ordering::SeqCst);
    let games = played.load(Ordering::SeqCst);
    let losses = games - wins - draws;
    let (total, max, count) = *stats.lock().unwrap();
    let mean = total.as_secs_f64() * 1000.0 / count.max(1) as f64;
    let score = (wins as f64 + 0.5 * draws as f64) / games.max(1) as f64;
    let (low, high) = elo_interval(wins, draws, losses);
    println!(
        "{} vs {} {mode}: {wins}/{games} won ({:.0}%), {draws} drawn/failed, score {:.1}%, Elo {:+.0} \
         [{low:+.0}, {high:+.0}]; strong thinks {mean:.3} ms mean, {} ms max over {count} answers; {:.0} s",
        args.first().map_or("hard", String::as_str),
        args.get(1).map_or("normal", String::as_str),
        100.0 * wins as f64 / games.max(1) as f64,
        100.0 * score,
        elo(score),
        max.as_millis(),
        started.elapsed().as_secs_f64()
    );
    let (total, longest, count) = *weak_stats.lock().unwrap();
    println!(
        "weak thinks {:.3} ms mean, {} ms max over {count} answers",
        total.as_secs_f64() * 1000.0 / count.max(1) as f64,
        longest.as_millis()
    );
    let deals = pairs.lock().unwrap().1;
    if deals.deals() > 0 {
        let (mean, half) = deals.score();
        println!(
            "deals played both ways {}: score {:.1} ± {:.1}%, Elo {:+.0} [{:+.0}, {:+.0}]",
            deals.deals(),
            100.0 * mean,
            100.0 * half,
            elo(mean),
            elo(mean - half),
            elo(mean + half)
        );
    }
    let places = pairs.lock().unwrap().3;
    if places.deals() > 0 {
        let (mean, half) = places.score();
        println!(
            "a strong seat outlasts a weak one {:.1} ± {:.1}%, Elo {:+.0} [{:+.0}, {:+.0}]",
            100.0 * mean,
            100.0 * half,
            elo(mean),
            elo(mean - half),
            elo(mean + half)
        );
    }
    probe::report();
    if std::env::var("AIM").is_ok() {
        let stats = *AIM.lock().unwrap();
        let names = [
            "aimed power by life rank (highest first)",
            "lethal attacks by life rank",
        ];
        for (name, row) in names.iter().zip(stats) {
            let total: f64 = row.iter().sum();
            let shares: Vec<String> = row
                .iter()
                .map(|v| format!("{:.0}%", 100.0 * v / total.max(1.0)))
                .collect();
            println!("{name}: {} of {total:.0} power", shares.join(" / "));
        }
    }
    if std::env::var("MISSED").is_ok() {
        missed::report();
    }
    let (judged, cut, played) = *CUTS.lock().unwrap();
    println!(
        "priority judgements {judged}, cut short by the budget {cut} ({:.1}%), of them still played {played}",
        100.0 * cut as f64 / judged.max(1) as f64
    );
    let (searches, overrides, with, points) = *searched.lock().unwrap();
    println!(
        "tree searches {searches}, overrides {overrides} ({:.1}%); games with an override {with}, scoring {:.1}%",
        100.0 * overrides as f64 / searches.max(1) as f64,
        100.0 * points / with.max(1) as f64
    );
}
