//! How often the plays a bot overlooks at priority come up: `play_gaps <pod|duel|giant> [level] [games] [first seed]
//! [threads]` plays the tables of `mtg_testkit::sense::decks` at the windows of a live table and counts, per 100 games,
//! the turns in which a seat had such a play and made none (`docs/bots.md`). `SHOW=n` names n cards of each.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

#[allow(dead_code)]
mod config;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction, PriorityOptions};
use mtg_engine::turn::Step;
use mtg_engine::{Decision, Engine};
use mtg_testkit::brain::windows::{Seated, Windows, asked};
use mtg_testkit::brain::{Level, SeatBrain, Seen, brain, paced_brain, rules, threat};
use mtg_testkit::harness::{PlayOptions, play_brains};
use mtg_testkit::sense::decks::{Mode, table};

/// What was counted, by kind and card.
static COUNTS: Mutex<BTreeMap<(&'static str, String), usize>> = Mutex::new(BTreeMap::new());

/// A brain whose plays at priority are read.
struct Read {
    inner: Box<dyn SeatBrain>,
    /// What was offered this turn and not used yet, by kind and card.
    open: BTreeSet<(&'static str, String)>,
    turn: u32,
    used: BTreeMap<String, usize>,
    /// The turns each answer in hand could be cast at the end of.
    waited: BTreeMap<ObjectId, u32>,
}

fn name(engine: &Engine, id: ObjectId) -> String {
    engine
        .state()
        .object(id)
        .map_or_else(String::new, |o| o.card().name.clone())
}

impl Read {
    fn note(&mut self, kind: &'static str, card: String) {
        *COUNTS.lock().unwrap().entry((kind, card)).or_default() += 1;
    }

    fn close(&mut self, turn: u32) {
        if turn != self.turn {
            for (kind, card) in std::mem::take(&mut self.open) {
                self.note(kind, card);
            }
            self.used.clear();
            self.turn = turn;
        }
    }

    fn offered(
        &mut self,
        engine: &Engine,
        seen: &Seen<'_>,
        options: &PriorityOptions,
        answer: &Answer,
    ) {
        let Answer::Priority(play) = answer else {
            return;
        };
        let ours = seen.is_active(seen.seat());
        let step = seen.turn().step();
        let empty = seen.stack().is_empty();
        let passes = *play == PriorityAction::Pass;
        if let PriorityAction::Activate(ability) = play {
            let key = format!("{ability:?}");
            let used = self.used.entry(key).or_default();
            *used += 1;
        }
        // The turn's last main phase: what is offered and passed by is left undone.
        if ours && empty && step == Step::Main2 && passes {
            for (kind, cards) in [
                ("suspend", &options.suspendable),
                ("foretell", &options.foretellable),
                ("plot", &options.plottable),
                ("face up", &options.turnable),
            ] {
                for id in cards {
                    self.open.insert((kind, name(engine, *id)));
                }
            }
            for face in options.faces.iter().filter(|face| face.prepared) {
                self.open.insert(("prepared spell", face.name.clone()));
            }
            for paid in &options.r114_payable {
                self.open.insert((
                    "paid effect",
                    format!("{paid:?}").chars().take(60).collect(),
                ));
            }
            if !options.endable.is_empty() || !options.ignorable.is_empty() {
                self.open.insert(("effect to end", String::new()));
            }
            for ability in &options.abilities {
                if seen.payment_mana(*ability) {
                    continue;
                }
                let card = name(engine, ability.object);
                let times = self.used.get(&format!("{ability:?}")).copied().unwrap_or(0);
                if times >= 3 {
                    self.open
                        .insert(("ability used three times and payable", card.clone()));
                }
                let zone = seen.zone(ability.object);
                if matches!(zone, Some(mtg_engine::zones::Zone::Hand(_))) {
                    self.open
                        .insert(("ability of a card in hand (cycling)", card));
                } else if matches!(zone, Some(mtg_engine::zones::Zone::Graveyard(_))) {
                    self.open.insert(("ability of a card in a graveyard", card));
                } else {
                    let rule = seen
                        .card(ability.object)
                        .and_then(|c| c.rules.get(ability.ability));
                    if rule.is_some_and(|rule| rules::any(rule.effects(), &rules::draws)) {
                        self.open.insert(("ability that draws", card));
                    } else {
                        self.open.insert(("another ability", card));
                    }
                }
            }
            for face in options
                .faces
                .iter()
                .filter(|face| face.land && face.face != 0)
            {
                self.open
                    .insert(("land on the back of a card", face.name.clone()));
            }
            for id in &options.castable {
                let Some(card) = seen.card(*id) else { continue };
                let read = threat::traits(card);
                let kind = match () {
                    () if read.permanent && read.fast => {
                        "castable at the end: a permanent with flash"
                    }
                    () if read.permanent => "castable at the end: a permanent",
                    () if read.counter => "castable at the end: a counterspell",
                    () if threat::interaction(card).is_some() => {
                        "castable at the end: another answer"
                    }
                    () if read.finds => "castable at the end: a card that finds others",
                    () => "castable at the end: another spell",
                };
                self.open.insert((kind, card.name.clone()));
                if threat::interaction(card).is_some() && !read.permanent {
                    let turns = self.waited.entry(*id).or_default();
                    *turns += 1;
                    if *turns == 4 {
                        let kind = match () {
                            () if read.counter => "answer castable four turns: a counterspell",
                            () if read.wipe => "answer castable four turns: a wipe",
                            () if read.fog => "answer castable four turns: a fog",
                            () if read.removal && read.fast => {
                                "answer castable four turns: fast removal"
                            }
                            () if read.removal => "answer castable four turns: slow removal",
                            () => "answer castable four turns: a trick or burn",
                        };
                        self.open.insert((kind, card.name.clone()));
                    }
                }
            }
        }
        // The land goes down although something that grows with it could be cast first.
        if let PriorityAction::PlayLand(_) = play {
            for id in &options.castable {
                let grows = seen.card(*id).is_some_and(|card| {
                    threat::traits(card).permanent && card.rules.iter().any(|rule| {
                        matches!(rule.as_ref(), mtg_cards::ability::Ability::Triggered { when, .. }
                                if rules::waits_for_entry(when, &rules::lands))
                    })
                });
                if grows {
                    self.note("a land before what grows with it", name(engine, *id));
                }
            }
        }
        // One spell cast where two others use the mana better.
        if let PriorityAction::CastSpell(id) = play
            && ours
            && empty
        {
            let open = threat::open_mana(seen, &seen.bodies());
            let cost = seen.mana_value(*id);
            let mut costs: Vec<u32> = options
                .castable
                .iter()
                .filter(|other| {
                    *other != id
                        && seen
                            .card(**other)
                            .is_some_and(|card| threat::traits(card).permanent)
                })
                .map(|id| seen.mana_value(*id))
                .filter(|mana| *mana > 0)
                .collect();
            costs.sort_unstable();
            let rest = open.saturating_sub(cost);
            let follows = costs.iter().any(|mana| *mana <= rest);
            let best = costs
                .iter()
                .enumerate()
                .flat_map(|(at, a)| costs[at + 1..].iter().map(move |b| a + b))
                .filter(|sum| *sum <= open)
                .max()
                .unwrap_or(0);
            if !follows && best > cost {
                self.note(
                    "one spell where two use more mana",
                    format!("{cost} for {best} of {open}"),
                );
            }
        }
    }
}

impl SeatBrain for Read {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let answer = self.inner.choose(decision, table);
        if let Some(engine) = table {
            self.close(engine.state().turn().number());
            if let DecisionKind::Priority(options) = &decision.kind
                && asked(engine.state(), decision, Windows::Live)
            {
                let seen = Seen::new(engine.state(), decision.player);
                self.offered(engine, &seen, options, &answer);
            }
        }
        answer
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args.first().map(String::as_str) {
        Some("duel") => Mode::Duel,
        Some("giant") => Mode::Giant,
        _ => Mode::Pod,
    };
    let level = args.get(1).cloned().unwrap_or_else(|| "normal".to_owned());
    let number = |at: usize, default: u64| args.get(at).map_or(default, |a| a.parse().unwrap());
    let (games, first, threads) = (number(2, 30), number(3, 1), number(4, 4));
    let shown: usize = std::env::var("SHOW").map_or(4, |s| s.parse().unwrap());
    let seats = if mode == Mode::Duel { 2 } else { 4 };
    let (next, turns) = (AtomicU64::new(0), AtomicU64::new(0));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let seed = first + next.fetch_add(1, Ordering::SeqCst);
                    if seed >= first + games {
                        break;
                    }
                    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
                        .map(|at| {
                            let seat = PlayerId::from_index(at);
                            let inner = match (config::named(&level), level.as_str()) {
                                (Some(config), _) => config::make(&config, seed, seat),
                                (None, "hard") => paced_brain(Level::Hard, seed, seat),
                                (None, "veryhard") => paced_brain(Level::VeryHard, seed, seat),
                                (None, "easy") => brain(Level::Easy, seed, seat, false),
                                _ => brain(Level::Normal, seed, seat, false),
                            };
                            let inner = Box::new(Seated {
                                inner,
                                windows: Windows::Live,
                            });
                            Box::new(Read {
                                inner,
                                open: BTreeSet::new(),
                                turn: 0,
                                used: BTreeMap::new(),
                                waited: BTreeMap::new(),
                            }) as Box<dyn SeatBrain>
                        })
                        .collect();
                    let options = PlayOptions {
                        check_invariants: false,
                        max_answers: 20_000,
                        ..PlayOptions::default()
                    };
                    let played =
                        play_brains(table(mode, seed).unwrap(), seed, options, &mut brains);
                    if let Ok(played) = played {
                        turns.fetch_add(u64::from(played.turns), Ordering::SeqCst);
                    }
                }
            });
        }
    });
    let mut kinds: BTreeMap<&str, Vec<(usize, String)>> = BTreeMap::new();
    for ((kind, card), times) in COUNTS.lock().unwrap().iter() {
        kinds.entry(kind).or_default().push((*times, card.clone()));
    }
    println!(
        "{mode:?} {level}: {games} games from seed {first}, {:.1} turns each",
        turns.load(Ordering::SeqCst) as f64 / games as f64
    );
    for (kind, mut cards) in kinds {
        cards.sort_by_key(|(times, _)| std::cmp::Reverse(*times));
        let all: usize = cards.iter().map(|(times, _)| times).sum();
        let most: Vec<String> = cards
            .iter()
            .take(shown)
            .map(|(n, card)| format!("{card} {n}"))
            .collect();
        println!(
            "{kind:<46} {:>7.1} per 100: {}",
            100.0 * all as f64 / games as f64,
            most.join(", ")
        );
    }
}
