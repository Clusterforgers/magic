//! The games the model of who wins is made from: tables of every kind the bots are measured at, by their seed alone, and
//! the positions written down from them.

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mtg_core::halt::{self, Halt};
use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::format::Commander;
use mtg_engine::rng::GameRng;
use mtg_engine::turn::Step;
use mtg_engine::{Decision, Engine, GameResult, GameSetup};
use mtg_testkit::brain::combo::decks::knowing;
use mtg_testkit::brain::combo::pilot::Pilot;
use mtg_testkit::brain::eval::evaluate;
use mtg_testkit::brain::knobs::Knobs;
use mtg_testkit::brain::threat::danger;
use mtg_testkit::brain::windows::{Seated, Windows};
use mtg_testkit::brain::winner::read;
use mtg_testkit::brain::{Level, SeatBrain, Seen, Settings, brain, given_up};
use mtg_testkit::commander_cards::combo_setup;
use mtg_testkit::harness::{PlayOptions, play_brains};
use mtg_testkit::pilot_decks::pilot_setup;
use mtg_testkit::sense::decks::{Mode, table};

use crate::config;
use crate::decks;
use crate::rows::{Kind, Row, write};

/// The longest an answer may take, as at a live table.
const GIVEN_UP: Duration = Duration::from_secs(8);
/// The processor time a game may take.
const GAME: Duration = Duration::from_secs(120);

/// A game to play: its decks, who plays them and the seat of the pilot.
struct Deal {
    kind: Kind,
    level: u8,
    pilot: Option<usize>,
    seats: usize,
    setup: GameSetup,
}

/// The levels of a table by their number in a row.
pub const LEVELS: [&str; 4] = ["easy", "normal*1", "normal*1:sims=12", "hard*0.05"];

/// The pod with two tuned decks among printed ones.
fn mixed(seed: u64) -> GameSetup {
    let mut rng = GameRng::substream(seed, 9_811);
    let (tuned, printed) = (decks::tuned(), decks::alike());
    let mut seats: Vec<&decks::Deck> = [tuned, tuned, printed, printed]
        .map(|pile| &pile[rng.index(pile.len())])
        .into();
    rng.shuffle(&mut seats);
    let cards = seats.iter().map(|deck| deck.cards.clone()).collect();
    let leaders = seats.iter().map(|deck| deck.commanders.clone()).collect();
    GameSetup::new(Arc::new(Commander), seed, cards).with_commanders(leaders)
}

/// The deal of `seed`: five kinds of duels, six of pods, a pilot at three of the eleven.
fn deal(seed: u64) -> Deal {
    let mut rng = GameRng::substream(seed, 9_810);
    let (kind, seats) = match seed % 11 {
        0 | 1 => (Kind::Duel, 2),
        2 | 3 => (Kind::PilotDuel, 2),
        4 => (Kind::ComboDuel, 2),
        5 | 6 => (Kind::Pod, 4),
        7 | 8 => (Kind::PilotPod, 4),
        9 => (Kind::ComboPod, 4),
        _ => (Kind::MixedPod, 4),
    };
    let level = match rng.index(20) {
        0 => 0,
        1..=14 => 1,
        15..=18 => 2,
        _ => 3,
    };
    let level = std::env::var("LEVEL").map_or(level, |level| level.parse().unwrap());
    let pilot = matches!(kind, Kind::PilotDuel | Kind::PilotPod).then(|| rng.index(seats));
    // `table` picks the kind of its decks by the seed's rest of three.
    let setup = match (kind, pilot) {
        (_, Some(pilot)) => pilot_setup(seats, seed, pilot).unwrap(),
        (Kind::Duel, _) => table(Mode::Duel, seed).unwrap(),
        (Kind::Pod, _) => table(Mode::Pod, seed).unwrap(),
        (Kind::MixedPod, _) => mixed(seed),
        _ => combo_setup(seats, seed, rng.index(2) == 0).unwrap(),
    };
    Deal {
        kind,
        level,
        pilot,
        seats,
        setup,
    }
}

/// The positions of a game under way.
#[derive(Default)]
struct Noted {
    rows: Vec<Row>,
    /// The turn and the moment noted last.
    last: (u32, bool),
}

/// A brain at whose questions positions are written down: one a turn, at its first main phase or after its combat, as
/// two of the seats read them.
struct Watched {
    inner: Box<dyn SeatBrain>,
    about: Row,
    noted: Arc<Mutex<Noted>>,
    clock: bool,
}

impl Watched {
    fn note(&self, engine: &Engine) {
        let state = engine.state();
        let turn = state.turn();
        if !state.stack().is_empty() {
            return;
        }
        let after = match turn.step() {
            Step::Main1 => false,
            Step::Main2 | Step::End => true,
            _ => return,
        };
        let mut rng = GameRng::substream(self.about.seed, 20_000 + u64::from(turn.number()));
        let mut noted = self.noted.lock().unwrap();
        if noted.last == (turn.number(), true) || after != (rng.index(5) >= 2) {
            return;
        }
        noted.last = (turn.number(), true);
        let alive: Vec<PlayerId> = state.alive_players().collect();
        let first = rng.index(alive.len());
        // Half of the readings know every list, as Hard does, the others their own alone.
        let knows = rng.index(2);
        for nth in 0..2 {
            let seat = alive[(first + nth * (1 + rng.index(alive.len() - 1))) % alive.len()];
            let seen = Seen::new(state, seat);
            let open = (knows + nth).is_multiple_of(2);
            let bodies = seen.bodies();
            let read = knowing(&seen, |_| open, || read(&seen, &bodies));
            let sides = read.sides.iter();
            noted.rows.push(Row {
                turn: turn.number(),
                round: read.round,
                seat: seat.index() as u8,
                open,
                after,
                commanders: read.commanders,
                evaluation: evaluate(&seen) as f32,
                sides: sides
                    .map(|side| {
                        let danger = danger(&seen, side.player, &bodies) as f32;
                        (side.player.index() as u8, danger, side.reads)
                    })
                    .collect(),
                ..self.about.clone()
            });
        }
    }
}

impl SeatBrain for Watched {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        if let Some(engine) = table.filter(|engine| !engine.announcing())
            && matches!(decision.kind, DecisionKind::Priority(_))
        {
            self.note(engine);
        }
        if !self.clock {
            return self.inner.choose(decision, table);
        }
        let halt = Halt::at(Instant::now() + GIVEN_UP);
        let answer = halt::caught(|| halt::until(halt, || self.inner.choose(decision, table)));
        answer.unwrap_or_else(|| given_up(decision))
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

/// The brain at `seat`: the pilot, or a bot of the table's level.
fn seated(deal: &Deal, seed: u64, seat: usize) -> Box<dyn SeatBrain> {
    let player = PlayerId::from_index(seat);
    let inner: Box<dyn SeatBrain> = if deal.pilot == Some(seat) {
        let knobs = Knobs {
            combos: 3.0,
            ..Knobs::TUNED
        };
        Box::new(Pilot::new(seed, player, Settings::NORMAL.paced(), knobs))
    } else if deal.level == 0 {
        brain(Level::Easy, seed, player, false)
    } else {
        let named = config::named(LEVELS[usize::from(deal.level)]);
        config::make(&named.unwrap(), seed, player)
    };
    Box::new(Seated {
        inner,
        windows: Windows::Live,
    })
}

/// The positions of the game of `seed`; none when nobody won it.
fn game(seed: u64) -> Option<Vec<Row>> {
    played(seed, true).0
}

/// [`game`] with a line that tells how it went, the same for two games that went alike. Without a `clock` neither an answer
/// nor the game is given up, so that it depends on its seed alone.
fn played(seed: u64, clock: bool) -> (Option<Vec<Row>>, String) {
    let deal = deal(seed);
    let noted = Arc::new(Mutex::new(Noted::default()));
    let about = Row {
        seed,
        kind: deal.kind,
        level: deal.level,
        pilot: deal.pilot.map(|seat| seat as u8),
        ..Row::default()
    };
    let mut brains: Vec<Box<dyn SeatBrain>> = (0..deal.seats)
        .map(|seat| {
            Box::new(Watched {
                inner: seated(&deal, seed, seat),
                about: about.clone(),
                noted: Arc::clone(&noted),
                clock,
            }) as Box<dyn SeatBrain>
        })
        .collect();
    let options = PlayOptions {
        max_answers: 30_000,
        check_invariants: false,
        runaway_fails: true,
        time_limit: clock.then_some(GAME),
        ..PlayOptions::default()
    };
    let begun = Instant::now();
    let played = play_brains(deal.setup.clone(), seed, options, &mut brains);
    if std::env::var("TELL").is_ok() {
        let level = LEVELS[usize::from(deal.level)];
        let secs = begun.elapsed().as_secs_f64();
        println!("seed {seed}: {:?} of {level}, {secs:.1} s", deal.kind);
    }
    let outcome = match played {
        Ok(outcome) => outcome,
        Err(failure) => {
            let why = failure.kind.to_string();
            println!("seed {seed}: no result, {why:.80}");
            return (None, format!("{why:.80}"));
        }
    };
    let told = format!(
        "{:?} in {} turns, {} answers, table {:x}",
        outcome.result, outcome.turns, outcome.answers, outcome.final_hash
    );
    let GameResult::Winner(winner) = outcome.result else {
        return (None, told);
    };
    let mut rows = std::mem::take(&mut noted.lock().unwrap().rows);
    for row in &mut rows {
        row.winner = winner.index() as u8;
        row.turns = outcome.turns;
    }
    (Some(rows), told)
}

/// Plays each game of `seeds` twice, on a thread of its own and on one of `threads` that played others before, and names
/// those that went another way.
pub fn same(seeds: std::ops::Range<u64>, threads: u64) {
    let next = AtomicU64::new(seeds.start);
    let differ = AtomicU64::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::SeqCst);
                    if seed >= seeds.end {
                        break;
                    }
                    let after = played(seed, false).1;
                    let alone = std::thread::spawn(move || played(seed, false).1)
                        .join()
                        .unwrap();
                    if after != alone {
                        differ.fetch_add(1, Ordering::SeqCst);
                        println!("seed {seed}: {alone} alone, {after} after others");
                    }
                }
            });
        }
    });
    let games = seeds.end - seeds.start;
    println!("{} of {games} games differ", differ.into_inner());
}

/// Plays the games of `seeds` on `threads` and writes their positions to `out`, in the order of the seeds.
pub fn play(seeds: std::ops::Range<u64>, threads: u64, out: &std::path::Path) {
    let begun = Instant::now();
    let next = AtomicU64::new(seeds.start);
    // Games done out of turn wait for those before them, so the file is the same however many threads play.
    let file = Mutex::new((
        std::io::BufWriter::new(std::fs::File::create(out).unwrap()),
        seeds.start,
        std::collections::BTreeMap::<u64, Vec<Row>>::new(),
    ));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::SeqCst);
                    if seed >= seeds.end {
                        break;
                    }
                    let rows = game(seed).unwrap_or_default();
                    let mut file = file.lock().unwrap();
                    let (writer, due, waiting) = &mut *file;
                    waiting.insert(seed, rows);
                    while let Some(rows) = waiting.remove(due) {
                        for row in &rows {
                            write(writer, row).unwrap();
                        }
                        *due += 1;
                        if *due % 100 == 0 {
                            writer.flush().unwrap();
                            let secs = begun.elapsed().as_secs();
                            println!("{} games, {secs} s", *due - seeds.start);
                        }
                    }
                }
            });
        }
    });
    file.into_inner().unwrap().0.flush().unwrap();
}
