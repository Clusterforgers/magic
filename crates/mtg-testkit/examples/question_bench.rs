//! What better answers to the questions beside priority and combat would gain: `cargo run --release -p mtg-testkit
//! --example question_bench -- <pod|duel|giant> <config> <games> <first seed> <threads>`. Bots of `config` (`config`,
//! `normal*1:sense=59`) play the tables of `mtg_testkit::sense`; every question with a choice is counted by kind, and
//! one in `EVERY` (8) is judged: the bot's answer and `TRIES` (10) random legal ones are played out in the same
//! `WORLDS` (8) redealt worlds. The best of them in one half of the worlds is scored in the other half, so chance alone
//! gains nothing. With `VERSUS=<config>` a second bot is asked every decision of the first instead, and where the two
//! differ both answers are played out in `WORLDS` worlds: what the first one's gain. With `REFUSED=1` every play the bot put
//! aside by a rule of its own and passed is played out against the pass: what each such rule loses. `SHOW=n` lists the n questions with the most to gain, `ONLY=<kind>` judges one kind, `BY=1` sums by
//! the asking card's question.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::{Decision, Engine};
use mtg_testkit::bot::RandomBot;
use mtg_testkit::brain::deep::{reward, rollout_settings};
use mtg_testkit::brain::eval::{Weights, evaluate_with};
use mtg_testkit::brain::tried::{Refusal, refusals};
use mtg_testkit::brain::{Deep, Horizon, Search, SeatBrain, Seen};
use mtg_testkit::harness::{PlayOptions, play_brains};
use mtg_testkit::sense::decks::{Mode, table};

#[allow(dead_code)]
#[path = "config/mod.rs"]
mod config;

fn number(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |v| v.parse().unwrap())
}

/// One judged question.
struct Row {
    kind: &'static str,
    asked: String,
    gain: f64,
    note: String,
}

/// What the watched games gave.
#[derive(Default)]
struct Found {
    counts: BTreeMap<&'static str, u64>,
    rows: Vec<Row>,
}

/// The source, the words and whether more than one answer is legal; `None` for priority, payments and combat.
fn question(decision: &Decision) -> Option<(Option<ObjectId>, String, bool)> {
    let more = |least: u32, most: u32, of: usize| most > 0 && (of > least as usize);
    Some(match &decision.kind {
        DecisionKind::BottomCards(o) => (None, "bottom".into(), o.hand.len() > o.count),
        DecisionKind::Discard(o) => (None, "to hand size".into(), o.hand.len() > o.count),
        DecisionKind::ChooseTargets(o) => (
            Some(o.source),
            format!(
                "{}{} {}-{}",
                if o.divide.is_some() { "SHARED " } else { "" },
                o.wording,
                o.min,
                o.max
            ),
            more(o.min, o.max, o.legal.len()),
        ),
        DecisionKind::ChooseMode(o) => (
            Some(o.source),
            format!("{}-{} modes", o.min, o.max),
            more(o.min, o.max, o.modes.len()),
        ),
        DecisionKind::ChooseNumber(o) => (Some(o.source), o.text.clone(), o.max != Some(o.min)),
        DecisionKind::ChooseName(o) => (Some(o.source), "name".into(), true),
        DecisionKind::DivideAmount(o) => (
            Some(o.source),
            o.text.clone(),
            o.among.len() > 1 && o.total as usize > o.among.len(),
        ),
        DecisionKind::RemoveCounters(o) => (Some(o.source), o.text.clone(), true),
        DecisionKind::ChooseCards(o) => (
            Some(o.source),
            o.text.clone(),
            more(o.min, o.max, o.from.len()),
        ),
        DecisionKind::OrderCards(o) => (Some(o.source), o.text.clone(), o.cards.len() > 1),
        DecisionKind::Scry(o) => (Some(o.source), "scry".into(), true),
        DecisionKind::YesNo(o) => (Some(o.source), o.text.clone(), !o.only_no),
        DecisionKind::ChooseOption(o) => (Some(o.source), o.text.clone(), o.options.len() > 1),
        DecisionKind::ChooseCosts(o) => (Some(o.source), "costs".into(), true),
        DecisionKind::OrderTriggers(o) => (None, "triggers".into(), o.triggers.len() > 1),
        DecisionKind::ChooseReplacement(o) => (None, o.text.clone(), o.candidates.len() > 1),
        _ => return None,
    })
}

/// `answer` with the names of its cards.
fn named(engine: &Engine, answer: &Answer) -> String {
    let mut shown = format!("{answer:?}");
    for object in engine.state().objects() {
        shown = shown.replace(&format!("ObjectId({})", object.id().0), &object.card().name);
    }
    shown.chars().take(260).collect()
}

/// The reward of `answer` in the world of `key`.
fn played(engine: &Engine, seat: PlayerId, answer: &Answer, key: u64, base: f64) -> f64 {
    let mut world = engine.clone();
    world.redeal(seat, key);
    let mut search = Search::new(seat, rollout_settings(Weights::NORMAL), key).judged(true);
    let seats = Seen::new(world.state(), seat).alive().len() as u32;
    // A refused answer is worth nothing.
    search
        .play_out(world, answer.clone(), Horizon::Turns(seats))
        .map_or(0.0, |(_, after)| {
            let score = evaluate_with(&Seen::new(after.state(), seat), Weights::NORMAL);
            reward(score, base, Deep::FULL.scale)
        })
}

/// A bot whose questions are counted and judged.
struct Watched {
    inner: Box<dyn SeatBrain>,
    seat: PlayerId,
    seed: u64,
    met: u64,
    /// The bot the first one is compared with.
    versus: Option<Box<dyn SeatBrain>>,
    found: Arc<Mutex<Found>>,
}

impl Watched {
    fn judge(
        &self,
        engine: &Engine,
        decision: &Decision,
        answer: &Answer,
    ) -> Option<(f64, String)> {
        let mut answers = vec![answer.clone()];
        for nth in 0..number("TRIES", 10) {
            let mut random = RandomBot::new(self.seed ^ self.met, 77 + nth);
            let other = random.choose_in(decision, engine.state());
            if !answers.contains(&other) {
                answers.push(other);
            }
        }
        if answers.len() < 2 {
            return None;
        }
        let base = evaluate_with(&Seen::new(engine.state(), self.seat), Weights::NORMAL);
        let worlds = number("WORLDS", 8);
        let told: Vec<Vec<f64>> = answers
            .iter()
            .map(|a| {
                (0..worlds)
                    .map(|w| played(engine, self.seat, a, 0xABCD_0000 + w * 7919, base))
                    .collect()
            })
            .collect();
        let half = |at: usize, odd: usize| -> f64 {
            let some: Vec<f64> = told[at].iter().skip(odd).step_by(2).copied().collect();
            some.iter().sum::<f64>() / some.len() as f64
        };
        let mut gain = 0.0;
        for odd in 0..2 {
            let best = (0..answers.len())
                .reduce(|a, b| {
                    if half(b, odd) > half(a, odd) + 1e-9 {
                        b
                    } else {
                        a
                    }
                })
                .unwrap();
            gain += (half(best, 1 - odd) - half(0, 1 - odd)) / 2.0;
        }
        let mean = |at: usize| half(at, 0) + half(at, 1);
        let best = (0..answers.len())
            .reduce(|a, b| if mean(b) > mean(a) + 1e-9 { b } else { a })
            .unwrap();
        let note = format!(
            "{} | rather {}",
            named(engine, answer),
            if best == 0 {
                "the same".into()
            } else {
                named(engine, &answers[best])
            }
        );
        Some((100.0 * gain, note))
    }
}

impl Watched {
    /// Notes what `answer` gains over the other bot's, where it gives another.
    fn compare(&mut self, engine: &Engine, decision: &Decision, answer: &Answer) {
        let Some(versus) = &mut self.versus else {
            return;
        };
        let other = versus.choose(decision, Some(engine));
        let kind = decision.kind.name();
        if std::env::var("ONLY").is_ok_and(|only| only != kind) {
            return;
        }
        *self.found.lock().unwrap().counts.entry(kind).or_default() += 1;
        if other == *answer || matches!(decision.kind, DecisionKind::Mulligan(_)) {
            return;
        }
        let base = evaluate_with(&Seen::new(engine.state(), self.seat), Weights::NORMAL);
        let worlds = number("WORLDS", 8);
        let mean = |answer: &Answer| {
            let of = |w: u64| played(engine, self.seat, answer, 0xABCD_0000 + w * 7919, base);
            (0..worlds).map(of).sum::<f64>() / worlds as f64
        };
        let gain = 100.0 * (mean(answer) - mean(&other));
        let (source, words, _) = question(decision).unwrap_or((None, String::new(), true));
        let name = source
            .and_then(|id| engine.state().source_object(id))
            .map_or_else(String::new, |object| object.card().name.clone());
        let turn = engine.state().turn();
        let row = Row {
            kind,
            asked: format!("{name}: {words}"),
            gain,
            note: format!(
                "{} t{} {:?} {} | before {}",
                self.seed,
                turn.number(),
                turn.step(),
                named(engine, answer),
                named(engine, &other)
            ),
        };
        self.found.lock().unwrap().rows.push(row);
    }
}

impl Watched {
    /// Notes what the best play put aside by each rule gains over the pass that was given.
    fn weigh_refused(&mut self, engine: &Engine, refused: Vec<Refusal>) {
        let mut best: BTreeMap<&'static str, Refusal> = BTreeMap::new();
        for refusal in refused {
            let held = best.get(refusal.why);
            if held.is_none_or(|held| refusal.gain > held.gain) {
                best.insert(refusal.why, refusal);
            }
        }
        let base = evaluate_with(&Seen::new(engine.state(), self.seat), Weights::NORMAL);
        let worlds = number("WORLDS", 8);
        let mean = |play: PriorityAction| {
            let answer = Answer::Priority(play);
            let of = |w: u64| played(engine, self.seat, &answer, 0xABCD_0000 + w * 7919, base);
            (0..worlds).map(of).sum::<f64>() / worlds as f64
        };
        let turn = engine.state().turn();
        for (why, refusal) in best {
            *self.found.lock().unwrap().counts.entry(why).or_default() += 1;
            self.met += 1;
            if !self.met.is_multiple_of(number("EVERY", 1)) {
                continue;
            }
            let gain = 100.0 * (mean(refusal.play.clone()) - mean(PriorityAction::Pass));
            let shown = named(engine, &Answer::Priority(refusal.play));
            let row = Row {
                kind: why,
                asked: shown.clone(),
                gain,
                note: format!(
                    "{} t{} {:?} seat {} judged {:+.1}",
                    self.seed,
                    turn.number(),
                    turn.step(),
                    self.seat.index(),
                    refusal.gain
                ),
            };
            self.found.lock().unwrap().rows.push(row);
        }
    }
}

impl SeatBrain for Watched {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let (answer, refused) = refusals(|| self.inner.choose(decision, table));
        let Some(engine) = table else { return answer };
        if number("REFUSED", 0) > 0 {
            if answer == Answer::Priority(PriorityAction::Pass) {
                self.weigh_refused(engine, refused);
            }
            return answer;
        }
        if self.versus.is_some() {
            self.compare(engine, decision, &answer);
            return answer;
        }
        let Some((source, words, true)) = question(decision) else {
            return answer;
        };
        let kind = decision.kind.name();
        *self.found.lock().unwrap().counts.entry(kind).or_default() += 1;
        self.met += 1;
        if std::env::var("ONLY").is_ok_and(|only| only != kind) {
            return answer;
        }
        let mix = (self.seed * 131 + self.met * 7 + self.seat.index() as u64 * 3)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            >> 40;
        if !mix.is_multiple_of(number("EVERY", 8)) {
            return answer;
        }
        if let Some((gain, note)) = self.judge(engine, decision, &answer) {
            let name = source
                .and_then(|id| engine.state().source_object(id))
                .map_or_else(String::new, |object| object.card().name.clone());
            let turn = engine.state().turn();
            self.found.lock().unwrap().rows.push(Row {
                kind,
                asked: format!("{name}: {words}"),
                gain,
                note: format!("{} t{} {:?} {note}", self.seed, turn.number(), turn.step()),
            });
        }
        answer
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args[0].as_str() {
        "duel" => Mode::Duel,
        "giant" => Mode::Giant,
        _ => Mode::Pod,
    };
    let bots = config::named(&args[1]).expect("a config such as normal*1");
    let versus = std::env::var("VERSUS")
        .ok()
        .map(|name| config::named(&name).unwrap());
    let at = |n: usize| args[n].parse::<u64>().unwrap();
    let (games, first, threads) = (at(2), at(3), at(4));
    let seats = if mode == Mode::Duel { 2 } else { 4 };
    let found = Arc::new(Mutex::new(Found::default()));
    let next = AtomicU64::new(0);
    let started = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let seed = first + next.fetch_add(1, Ordering::SeqCst);
                    if seed >= first + games {
                        break;
                    }
                    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
                        .map(|seat| {
                            let seat = PlayerId::from_index(seat);
                            Box::new(Watched {
                                inner: config::make(&bots, seed, seat),
                                seat,
                                seed,
                                met: 0,
                                versus: versus
                                    .as_ref()
                                    .map(|other| config::make(other, seed, seat)),
                                found: found.clone(),
                            }) as Box<dyn SeatBrain>
                        })
                        .collect();
                    let options = PlayOptions {
                        max_answers: 12_000,
                        auto_pass: true,
                        ..PlayOptions::default()
                    };
                    let _ = play_brains(table(mode, seed).unwrap(), seed, options, &mut brains);
                    eprintln!("seed {seed} done, {:.0} s", started.elapsed().as_secs_f64());
                }
            });
        }
    });
    let found = found.lock().unwrap();
    println!(
        "{mode:?} {}: {games} games from seed {first}, {:.0} s",
        args[1],
        started.elapsed().as_secs_f64()
    );
    println!("kind                 a game  judged  gain a question (of 100)  gain a game");
    let mut kinds: Vec<(f64, String)> = found
        .counts
        .iter()
        .map(|(kind, count)| {
            let gains: Vec<f64> = found
                .rows
                .iter()
                .filter(|r| r.kind == *kind)
                .map(|r| r.gain)
                .collect();
            let n = gains.len().max(1) as f64;
            let mean = gains.iter().sum::<f64>() / n;
            let spread = 1.96 * gains.iter().map(|g| (g - mean).powi(2)).sum::<f64>().sqrt() / n;
            // Beside another bot every difference is judged, else a share of the questions.
            let of = if versus.is_some() && number("REFUSED", 0) == 0 {
                gains.len() as u64
            } else {
                *count
            };
            let a_game = of as f64 / games as f64;
            (
                a_game * mean,
                format!(
                    "{kind:<20} {a_game:>6.2} {:>7}  {mean:>8.2} ± {spread:<8.2}      {:>8.2}",
                    gains.len(),
                    a_game * mean
                ),
            )
        })
        .collect();
    kinds.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, line) in kinds {
        println!("{line}");
    }
    let mut rows: Vec<&Row> = found.rows.iter().collect();
    rows.sort_by(|a, b| b.gain.total_cmp(&a.gain));
    let shown = number("SHOW", 40) as usize;
    let told = |row: &Row| {
        println!(
            "{:>6.1} {} [{}] {}",
            row.gain, row.kind, row.asked, row.note
        );
    };
    rows.iter().take(shown).for_each(|row| told(row));
    if versus.is_some() {
        println!("the worst:");
        rows.iter().rev().take(shown).for_each(|row| told(row));
    }
    if number("BY", 0) > 0 {
        let mut by: BTreeMap<(&str, &str), (u32, f64)> = BTreeMap::new();
        for row in &found.rows {
            let sum = by.entry((row.kind, &row.asked)).or_default();
            sum.0 += 1;
            sum.1 += row.gain;
        }
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
        for ((kind, asked), (n, gain)) in by.into_iter().take(60) {
            println!("sum {gain:>7.1} of {n:>3} {kind} [{asked}]");
        }
    }
}
