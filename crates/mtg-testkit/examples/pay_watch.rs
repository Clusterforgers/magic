//! What the payments of whole games give up: `cargo run --release -p mtg-testkit --example pay_watch -- <pod|duel|giant>
//! <config> [games] [first seed] [threads]` plays the tables of `bot_sense` with equal bots, and counts each payment that
//! takes more than plain mana (a sacrificed source, a creature that taps, a card out of the graveyard, life), whether
//! another way without it was there, and what it cost afterwards: a turn that ended one mana short of a card in hand, an
//! attack the creature could have blocked, a card the other way leaves castable and that is not cast. `SHOW=<n>` prints
//! that many of each; `LISTS=1` plays the printed lists alone.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

#[allow(dead_code)]
#[path = "config/mod.rs"]
mod config;

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, Decision, DecisionKind, PayChoice, PayOptions};
use mtg_engine::events::Event;
use mtg_engine::help::{Help, Offered};
use mtg_engine::mana::{ManaOption, ManaPool, Payment, auto_payment_with, can_afford_with};
use mtg_engine::mana_tally::mana_now;
use mtg_engine::spend::Spend;
use mtg_engine::zones::Zone;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::windows::Seated;
use mtg_testkit::brain::{SeatBrain, Seen};
use mtg_testkit::sense::decks::{Mode, table};

/// The most answers one game takes.
const ANSWERS: usize = 12_000;

/// What a payment takes beside plain mana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// A source that is sacrificed or exiled.
    Given,
    /// A creature that convokes, or a creature or artifact that helps in another way.
    Helper,
    /// A card of the graveyard.
    Delved,
    /// Life, as a symbol, a cost or damage.
    Life,
    /// A creature tapped for its mana.
    Creature,
}

const KINDS: [Kind; 5] = [
    Kind::Given,
    Kind::Helper,
    Kind::Delved,
    Kind::Life,
    Kind::Creature,
];

/// A payment that took something, until what it cost is known.
struct Open {
    seat: PlayerId,
    kind: Kind,
    /// Another way to pay without the kind was there.
    other: bool,
    taken: Vec<ObjectId>,
    until: u32,
    missed: bool,
    text: String,
}

/// A card the payment puts out of reach where another keeps it.
struct Short {
    seat: PlayerId,
    turn: u32,
    card: ObjectId,
    way: &'static str,
    text: String,
}

#[derive(Default, Clone, Copy)]
struct Count {
    taken: u64,
    other: u64,
    cost: u64,
    cost_other: u64,
}

#[derive(Default)]
struct Tally {
    games: u64,
    payments: u64,
    kinds: BTreeMap<Kind, Count>,
    shorts: BTreeMap<&'static str, (u64, u64)>,
    shown: BTreeMap<String, u64>,
}

fn name(engine: &Engine, id: ObjectId) -> String {
    let object = engine.state().object(id);
    object.map_or_else(|| "?".into(), |o| o.card().name.clone())
}

fn hurts(option: &ManaOption) -> bool {
    option.life > 0 || option.ce8_dealt > 0
}

/// What `payment` takes of `kind`.
fn taken(engine: &Engine, options: &PayOptions, payment: &Payment, kind: Kind) -> Vec<ObjectId> {
    let used = |test: &dyn Fn(&ManaOption) -> bool| -> Vec<ObjectId> {
        let taps = payment.taps.iter().filter(|tap| {
            let mut of = options.sources.iter().filter(|o| o.source == **tap);
            of.any(test)
        });
        taps.map(|tap| tap.object).collect()
    };
    match kind {
        Kind::Given => used(&|o| o.sacrifice || o.exile),
        Kind::Helper => (payment.convoke.iter().map(|c| c.creature))
            .chain(payment.improvise.iter().copied())
            .collect(),
        Kind::Delved => payment.delve.clone(),
        Kind::Life if payment.life > 0 => vec![options.spell],
        Kind::Life => used(&hurts),
        Kind::Creature => {
            let seen = Seen::new(engine.state(), PlayerId::from_index(0));
            used(&|o| {
                !o.tapless
                    && !o.sacrifice
                    && seen.body(o.source.object).is_some_and(|b| b.is_creature())
            })
        }
    }
}

/// The automatic payment with the sources that `may` pay and `help`.
fn pay(
    options: &PayOptions,
    may: impl Fn(&ManaOption) -> bool,
    help: Help<'_>,
    life: i32,
) -> Option<Payment> {
    let sources: Vec<ManaOption> = options.sources.iter().filter(|o| may(o)).cloned().collect();
    auto_payment_with(
        &options.cost,
        &options.pool,
        &sources,
        help,
        life,
        &options.spend,
    )
}

/// A payment that takes nothing of `kind`.
fn without(engine: &Engine, options: &PayOptions, kind: Kind) -> Option<Payment> {
    let creature = |id: ObjectId| {
        let seen = Seen::new(engine.state(), PlayerId::from_index(0));
        seen.body(id).is_some_and(|b| b.is_creature())
    };
    let help: Offered = match kind {
        Kind::Helper => Offered {
            convoke: Vec::new(),
            improvise: Vec::new(),
            ..(*options.help).clone()
        },
        Kind::Delved => Offered {
            delve: Vec::new(),
            ..(*options.help).clone()
        },
        _ => (*options.help).clone(),
    };
    let may = |o: &ManaOption| match kind {
        Kind::Given => !(o.sacrifice || o.exile),
        Kind::Life => !hurts(o),
        Kind::Creature => !creature(o.source.object),
        _ => true,
    };
    let life = if kind == Kind::Life { 0 } else { options.life };
    pay(options, may, help.help(), life)
}

/// The costs of what `seat` may still cast from its hand and command zone.
fn wanted(seen: &Seen<'_>, seat: PlayerId, paid: ObjectId) -> Vec<(ObjectId, ManaCost)> {
    let state = seen.state();
    let own = seen.is_active(seat);
    let hand = state.zone(Zone::Hand(seat)).iter();
    hand.chain(state.zone(Zone::Command(seat)).iter())
        .copied()
        .filter(|id| *id != paid)
        .filter_map(|id| {
            let card = state.object(id)?.card();
            let instant = card.is_type(mtg_core::card::CardType::Instant);
            let cost = card.mana_cost.clone()?;
            let taxed = state.commander_tax(id) > 0;
            ((own || instant) && !taxed).then_some((id, cost))
        })
        .collect()
}

/// Which of `next` the sources `payment` leaves can pay; creatures that help are not counted there.
fn reach(options: &PayOptions, payment: &Payment, next: &[(ObjectId, ManaCost)]) -> Vec<bool> {
    let gone = |id: ObjectId| {
        payment.taps.iter().any(|tap| tap.object == id)
            || payment.convoke.iter().any(|c| c.creature == id)
            || payment.improvise.contains(&id)
    };
    let left: Vec<ManaOption> = (options.sources.iter())
        .filter(|o| !gone(o.source.object))
        .cloned()
        .collect();
    let pool = ManaPool::default();
    next.iter()
        .map(|(_, cost)| can_afford_with(cost, &pool, &left, Help::NONE, 0, &Spend::other()))
        .collect()
}

/// The ways to pay that spare mana: as much help as there is, life for its symbols, and no source of one permanent.
fn ways(options: &PayOptions) -> Vec<(&'static str, Payment)> {
    let mut ways = Vec::new();
    let all = || options.help.help();
    // Sources leave one at a time while what is offered pays without them.
    let mut out: Vec<ObjectId> = Vec::new();
    let mut ids: Vec<ObjectId> = options.sources.iter().map(|o| o.source.object).collect();
    ids.dedup();
    let helps = !options.help.is_empty();
    if (helps || options.max_life > 0) && ids.len() <= 30 {
        for id in &ids {
            let may = |o: &ManaOption| {
                o.source.object != *id && !out.contains(&o.source.object) && !o.sacrifice
            };
            if pay(options, may, all(), options.life).is_some() {
                out.push(*id);
            }
        }
        let may = |o: &ManaOption| !out.contains(&o.source.object) && !o.sacrifice;
        if let Some(paid) = pay(options, may, all(), options.life) {
            let way = if paid.life > 0 { "life" } else { "help" };
            ways.push((way, paid));
        }
    }
    for id in ids.iter().take(16) {
        let may = |o: &ManaOption| o.source.object != *id && !o.sacrifice && !o.exile;
        if let Some(paid) = pay(options, may, Help::NONE, 0) {
            ways.push(("source", paid));
        }
    }
    ways
}

struct Watch<'a> {
    tally: &'a Mutex<Tally>,
    seed: u64,
    show: u64,
    open: Vec<Open>,
    shorts: Vec<Short>,
}

impl Watch<'_> {
    fn tell(&self, tally: &mut Tally, what: &str, text: &str) {
        let shown = tally.shown.entry(what.to_owned()).or_default();
        if *shown < self.show {
            *shown += 1;
            println!("{what}: {text}");
        }
    }

    fn paid(
        &mut self,
        engine: &Engine,
        decision: &Decision,
        options: &PayOptions,
        answer: &Answer,
    ) {
        let payment = match answer {
            Answer::PayMana(PayChoice::Auto) => options.proposal.as_deref().cloned(),
            Answer::PayMana(PayChoice::Manual(payment)) => Some(payment.clone()),
            _ => None,
        };
        let Some(payment) = payment else {
            return;
        };
        let (state, seat) = (engine.state(), decision.player);
        let turn = state.turn().number();
        self.tally.lock().unwrap().payments += 1;
        let head = format!(
            "seed {} turn {turn} {:?} seat {} pays {} for {}",
            self.seed,
            state.turn().step(),
            seat.index(),
            options.cost,
            name(engine, options.spell),
        );
        for kind in KINDS {
            let taken = taken(engine, options, &payment, kind);
            if taken.is_empty() {
                continue;
            }
            let way = without(engine, options, kind);
            let names: Vec<String> = taken.iter().map(|id| name(engine, *id)).collect();
            let other = way.as_ref().map(|way| {
                let taps = way.taps.iter().map(|tap| name(engine, tap.object));
                let help = way.convoke.iter().map(|c| name(engine, c.creature));
                taps.chain(help).collect::<Vec<_>>().join(", ")
            });
            self.open.push(Open {
                seat,
                kind,
                other: way.is_some(),
                taken,
                until: turn + if kind == Kind::Given { 8 } else { 3 },
                missed: false,
                text: format!("{head} with {}; else {other:?}", names.join(", ")),
            });
        }
        let next = wanted(&Seen::new(state, seat), seat, options.spell);
        if next.is_empty() || next.len() > 12 {
            return;
        }
        let now = reach(options, &payment, &next);
        let count = |reach: &[bool]| reach.iter().filter(|r| **r).count();
        let best = ways(options)
            .into_iter()
            .map(|(way, paid)| (way, reach(options, &paid, &next), paid))
            .max_by_key(|(_, reached, _)| count(reached));
        if let Some((way, reached, paid)) = best
            && count(&reached) > count(&now)
        {
            let at = (0..next.len())
                .find(|at| reached[*at] && !now[*at])
                .unwrap();
            let taps = paid.taps.iter().map(|tap| name(engine, tap.object));
            let help = paid.convoke.iter().map(|c| name(engine, c.creature));
            let by: Vec<String> = taps.chain(help).collect();
            self.shorts.push(Short {
                seat,
                turn,
                card: next[at].0,
                way,
                text: format!(
                    "{head}; {} was left by {}",
                    name(engine, next[at].0),
                    by.join(", ")
                ),
            });
        }
    }

    /// What the answer's events say of the payments still open.
    fn happened(&mut self, engine: &Engine, told: usize) {
        let state = engine.state();
        for event in &engine.events()[told..] {
            match event {
                Event::SpellCast { object, .. } => {
                    self.shorts.retain(|short| short.card != *object);
                }
                Event::AttackersDeclared { attackers, .. } => {
                    for open in &mut self.open {
                        if !matches!(open.kind, Kind::Helper | Kind::Creature) || open.missed {
                            continue;
                        }
                        let seen = Seen::new(state, open.seat);
                        let held = open.taken.iter().filter_map(|id| seen.body(*id));
                        let held: Vec<_> = held
                            .filter(|b| {
                                b.is_creature()
                                    && state
                                        .object(b.id)
                                        .is_some_and(|o| o.permanent().is_some_and(|p| p.tapped()))
                            })
                            .collect();
                        let at_seat = attackers.iter().filter(|(_, target)| {
                            matches!(target, mtg_engine::combat::AttackTarget::Player(p) if *p == open.seat)
                        });
                        for (attacker, _) in at_seat {
                            let Some(body) = seen.body(*attacker) else {
                                continue;
                            };
                            // One that holds it or takes it along.
                            open.missed |= held.iter().any(|own| {
                                body.blockable_by(own)
                                    && (own.toughness() > body.power()
                                        || own.power() >= body.toughness())
                            });
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// The turn of `seat` ends with its hand and mana as they are.
    fn turned(&mut self, engine: &Engine, seat: PlayerId, over: bool) {
        let state = engine.state();
        let turn = state.turn().number();
        if self
            .open
            .iter()
            .any(|open| open.kind == Kind::Given && open.seat == seat)
        {
            let mana = mana_now(state, seat).total;
            let next = wanted(&Seen::new(state, seat), seat, ObjectId(0));
            let short = next.iter().any(|(_, cost)| cost.mana_value() == mana + 1);
            for open in &mut self.open {
                open.missed |= open.kind == Kind::Given && open.seat == seat && short;
            }
        }
        let mut tally = self.tally.lock().unwrap();
        let (done, open): (Vec<Open>, Vec<Open>) = (std::mem::take(&mut self.open).into_iter())
            .partition(|open| over || open.missed || open.until <= turn);
        self.open = open;
        for open in done {
            let count = tally.kinds.entry(open.kind).or_default();
            count.taken += 1;
            count.other += u64::from(open.other);
            count.cost += u64::from(open.missed);
            count.cost_other += u64::from(open.missed && open.other);
            if open.other {
                let what = format!(
                    "{:?}{}",
                    open.kind,
                    if open.missed { " missed" } else { "" }
                );
                self.tell(&mut tally, &what, &open.text);
            }
        }
        let (done, left): (Vec<Short>, Vec<Short>) = (std::mem::take(&mut self.shorts).into_iter())
            .partition(|short| over || short.turn < turn || short.seat == seat);
        self.shorts = left;
        for short in done {
            let held = [Zone::Hand(short.seat), Zone::Command(short.seat)];
            let held = held
                .iter()
                .any(|zone| state.zone(*zone).contains(&short.card));
            let count = tally.shorts.entry(short.way).or_default();
            count.0 += 1;
            count.1 += u64::from(held);
            if held {
                self.tell(
                    &mut tally,
                    &format!("second spell by {}", short.way),
                    &short.text,
                );
            }
        }
    }
}

fn played(mode: Mode, config: &config::Config, seed: u64, tally: &Mutex<Tally>, show: u64) {
    let setup = table(mode, seed).unwrap();
    let mut engine = Engine::new(setup).unwrap();
    let seats = engine.state().alive_players().count();
    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
        .map(|seat| {
            let inner = config::make(config, seed, PlayerId::from_index(seat));
            let windows = config.windows.unwrap_or_default();
            Box::new(Seated { inner, windows }) as Box<dyn SeatBrain>
        })
        .collect();
    let mut watch = Watch {
        tally,
        seed,
        show,
        open: Vec::new(),
        shorts: Vec::new(),
    };
    for _ in 0..ANSWERS {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = brains[decision.player.index()].choose(&decision, Some(&engine));
        if let DecisionKind::PayMana(options) = &decision.kind {
            watch.paid(&engine, &decision, options, &answer);
        }
        let told = engine.events().len();
        let (turn, active) = (
            engine.state().turn().number(),
            engine.state().turn().active(),
        );
        let before = engine.clone();
        if apply_answer(&mut engine, &decision, answer).is_err() {
            break;
        }
        watch.happened(&engine, told);
        if engine.state().turn().number() != turn {
            watch.turned(&before, active, false);
        }
    }
    watch.turned(&engine, engine.state().turn().active(), true);
    tally.lock().unwrap().games += 1;
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args[0].as_str() {
        "pod" => Mode::Pod,
        "duel" => Mode::Duel,
        "giant" => Mode::Giant,
        other => panic!("unknown mode {other}"),
    };
    let config = config::named(&args[1]).expect("a level of `config`");
    let number = |at: usize, other: u64| args.get(at).map_or(other, |n| n.parse().unwrap());
    let (games, first, threads) = (number(2, 40), number(3, 2_500_000), number(4, 4));
    let show = std::env::var("SHOW").map_or(0, |n| n.parse().unwrap());
    let lists = std::env::var_os("LISTS").is_some();
    let tally = Mutex::new(Tally::default());
    let next = AtomicU64::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::SeqCst);
                    if at >= games {
                        break;
                    }
                    // Every third table seats the printed lists.
                    let seed = if lists {
                        first.next_multiple_of(3) + 3 * at
                    } else {
                        first + at
                    };
                    played(mode, &config, seed, &tally, show);
                }
            });
        }
    });
    let tally = tally.lock().unwrap();
    println!("{} games, {} payments", tally.games, tally.payments);
    println!("kind: taken, another way there, it cost something, both");
    for (kind, count) in &tally.kinds {
        let Count {
            taken,
            other,
            cost,
            cost_other,
        } = count;
        println!("{kind:?}: {taken}, {other}, {cost}, {cost_other}");
    }
    println!("another card left castable by: payments, of them the card is not cast that turn");
    for (way, (all, held)) in &tally.shorts {
        println!("{way}: {all}, {held}");
    }
}
