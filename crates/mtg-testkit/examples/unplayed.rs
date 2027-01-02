//! Which of the most played cards a bot never uses: `unplayed [cards] [config] [threads]` holds each card in hand at five
//! tables (`mtg_testkit::unplayed`), lays each permanent on the table at the same five, and lists by what the rules do
//! how many cards were never cast and how many abilities never used where they could be. `SHOW=n` names n cards of each
//! group, `OUT=<file>` writes one JSON line a card, `WHY=<name;name>` shows what the seat makes of these cards alone
//! and the plays a rule puts aside,
//! `WORTH=n` with `WHY` plays each of these cards on from the hand in n redealt worlds, cast and not cast at the first
//! main phase that offers it, Normal at every seat, and prints how many more games of a hundred the cast wins,
//! `RATCHET=1` writes the ratchet `tests/game/unplayed.rs` holds.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::pedantic)]

#[allow(dead_code)]
mod config;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction, PriorityOptions};
use mtg_engine::{Decision, Engine};
use mtg_testkit::brain::priority;
use mtg_testkit::brain::seen::Seen;
use mtg_testkit::brain::sim::{Horizon, Search, Settings};
use mtg_testkit::brain::table::alike;
use mtg_testkit::brain::tried::refusals;
use mtg_testkit::brain::{Level, SeatBrain, brain};
use mtg_testkit::corpus;
use mtg_testkit::overlooked::{Care, Gain, judge};
use mtg_testkit::unplayed::{
    Made, Place, Printed, STANDS, Watched, at_every_table, by_tag, popular, ratchet_file, stays,
    table, tags, waits, watch,
};
use serde_json::json;

/// What became of one card.
struct Row {
    card: Printed,
    tags: BTreeSet<String>,
    waits: bool,
    hand: Vec<Watched>,
    table: Vec<Watched>,
}

/// The watched seat by `config` and three more by Normal.
fn seats(config: &str) -> Vec<Box<dyn SeatBrain>> {
    let first = config::named(config).map(|config| config::make(&config, 1, PlayerId(0)));
    let others = (1..4).map(|at| brain(Level::Normal, at + 1, PlayerId(at), false));
    first.into_iter().chain(others).collect()
}

/// A brain that prints the plays it puts aside although they beat a pass, each with the rule that does.
struct Told(Box<dyn SeatBrain>);

impl SeatBrain for Told {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let (answer, refused) = refusals(|| self.0.choose(decision, table));
        for aside in refused {
            println!(
                "  aside: {:?} {} ({:+.2})",
                aside.play, aside.why, aside.gain
            );
        }
        answer
    }
}

/// Prints what each play of `card` is worth beside the pass wherever it is offered, and what the seat does.
fn why(card: &Printed, config: &str) {
    for place in [Place::Hand, Place::Table] {
        if place == Place::Table && !stays(&corpus::card(&card.name).unwrap()) {
            continue;
        }
        for stand in STANDS {
            println!("== {} ({}) {place:?} {stand:?}", card.name, card.rank);
            let Ok(table) = table(card, stand, place) else {
                continue;
            };
            let mut seats = seats(config);
            let asked = seats.remove(0);
            seats.insert(0, Box::new(Told(asked)));
            watch(
                table,
                &card.name,
                &mut seats,
                &mut |engine, decision, answer| {
                    weigh(engine, decision, answer, &card.name);
                },
            );
        }
    }
}

/// Prints the plays of the card called `name` that `decision` offers with their worth, and `answer`.
fn weigh(engine: &Engine, decision: &Decision, answer: &Answer, name: &str) {
    let state = engine.state();
    let seen = Seen::new(state, decision.player);
    let when = format!(
        "t{} {:?} stack {}",
        state.turn().number(),
        state.turn().step(),
        state.stack().len()
    );
    let DecisionKind::Priority(options) = &decision.kind else {
        if !matches!(decision.kind, DecisionKind::PayMana(_)) {
            let text = format!("{answer:?}");
            println!(
                "  {when} {}: {}",
                decision.kind.name(),
                &text[..text.len().min(110)]
            );
        }
        return;
    };
    if priority::window(&seen) == priority::Window::Idle {
        return;
    }
    let called = |id| {
        state
            .object(id)
            .is_some_and(|object| object.card().name == name)
    };
    let mut plays = priority::plays(&seen, options);
    plays.retain(|play| match play {
        PriorityAction::CastSpell(id) => called(*id),
        PriorityAction::Activate(ability) => called(ability.object),
        _ => false,
    });
    let mut search = Search::new(decision.player, Settings::NORMAL, 1);
    let combat = priority::window(&seen) == priority::Window::Combat;
    let horizon = if combat {
        Horizon::EndOfTurn
    } else {
        Horizon::Settle
    };
    let pass = Answer::Priority(PriorityAction::Pass);
    let stands = (combat || !state.stack().is_empty())
        .then(|| search.outcome(engine, pass, horizon))
        .flatten();
    let stands = stands.unwrap_or_else(|| search.stands(engine));
    for play in plays {
        let text = format!("{play:?}");
        match search.played(engine, Answer::Priority(play), horizon) {
            Some((outcome, mut after)) => println!(
                "  {when} {}: {:+.2}{}{}{}",
                &text[..text.len().min(110)],
                outcome.score - stands.score,
                if outcome.lasting == stands.lasting {
                    " nothing lasts"
                } else {
                    ""
                },
                if alike(engine, &after, decision.player) {
                    " alike"
                } else {
                    ""
                },
                opened(options, &mut after),
            ),
            None => println!("  {when} {text}: refused"),
        }
    }
    if !matches!(answer, Answer::Priority(PriorityAction::Pass)) {
        println!("  {when} -> {answer:?}");
    }
}

/// Prints for each table how often the seat wins more by casting `card` from its hand than by passing, over `worlds`.
fn worth(card: &Printed, config: &str, worlds: usize) {
    let mut all = Gain::default();
    for stand in STANDS {
        let Ok(table) = table(card, stand, Place::Hand) else {
            continue;
        };
        let mut first: Option<(Engine, PriorityAction, bool)> = None;
        let mut meet = |engine: &Engine, decision: &Decision, answer: &Answer| {
            let DecisionKind::Priority(options) = &decision.kind else {
                return;
            };
            let state = engine.state();
            let seen = Seen::new(state, decision.player);
            let named = |id: &&mtg_core::ids::ObjectId| {
                state
                    .object(**id)
                    .is_some_and(|o| o.card().name == card.name)
            };
            let main = priority::window(&seen) == priority::Window::Main;
            if let Some(id) = options.castable.iter().find(named)
                && main
                && first.is_none()
            {
                let cast = PriorityAction::CastSpell(*id);
                let does = *answer == Answer::Priority(cast.clone());
                first = Some((engine.clone(), cast, does));
            }
        };
        watch(table, &card.name, &mut seats(config), &mut meet);
        let Some((engine, cast, does)) = first else {
            println!("{} {stand:?}: not offered", card.name);
            continue;
        };
        let pair = [PriorityAction::Pass, cast].map(Answer::Priority);
        let seat = PlayerId(0);
        let care = Care::sure(worlds);
        if let Some(found) = judge(&engine, seat, &pair, &care, 0x0B71).finalist {
            let gain = found.fresh;
            println!(
                "{} {stand:?}: {:+.0} ± {:.0}{}",
                card.name,
                100.0 * gain.mean(),
                196.0 * gain.error(),
                if does { ", cast" } else { "" }
            );
            all.add(gain.mean());
        }
    }
    println!("{}: {:+.1} on average", card.name, 100.0 * all.mean());
}

/// The cards that can be cast in `after` and are not in `before`.
fn opened(before: &PriorityOptions, after: &mut Engine) -> String {
    after.read_all();
    let Some(DecisionKind::Priority(now)) = after.decision().map(|asked| &asked.kind) else {
        return String::new();
    };
    let new = now
        .castable
        .iter()
        .filter(|id| !before.castable.contains(id));
    let names = new.filter_map(|id| Some(after.state().object(*id)?.card().name.as_str()));
    let names: Vec<&str> = names.collect();
    if names.is_empty() {
        String::new()
    } else {
        format!(" opens {}", names.join(", "))
    }
}

fn row(card: &Printed, config: &str) -> Row {
    let definition = corpus::card(&card.name).unwrap();
    let play = |place: Place| at_every_table(card, place, &|| seats(config));
    Row {
        tags: tags(&definition),
        waits: waits(&definition),
        hand: play(Place::Hand),
        table: if stays(&definition) {
            play(Place::Table)
        } else {
            Vec::new()
        },
        card: card.clone(),
    }
}

/// Prints the groups of `rows` with their share never used, the largest first.
fn groups(rows: &[(&BTreeSet<String>, &Row, bool)], show: usize) {
    let mut groups: Vec<_> = by_tag(rows.iter().map(|(tags, _, unused)| (*tags, *unused)))
        .into_iter()
        .filter(|(_, (_, unused))| *unused > 0)
        .collect();
    groups.sort_by_key(|(_, (all, unused))| (std::cmp::Reverse(*unused), *all));
    for (tag, (all, unused)) in groups {
        let names: Vec<String> = rows
            .iter()
            .filter(|(tags, _, idle)| *idle && tags.contains(&tag))
            .take(show)
            .map(|(_, row, _)| format!("{} ({})", row.card.name, row.card.rank))
            .collect();
        println!("  {unused:4} of {all:4}  {tag}: {}", names.join("; "));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let count: usize = args.first().map_or(500, |n| n.parse().unwrap());
    let config = args.get(1).map_or("normal*1", String::as_str);
    let threads: usize = args.get(2).map_or(4, |n| n.parse().unwrap());
    let show: usize = std::env::var("SHOW").map_or(4, |n| n.parse().unwrap());
    let cards = popular(count).unwrap();
    if let Ok(names) = std::env::var("WHY") {
        for card in cards
            .iter()
            .filter(|card| names.split(';').any(|name| name == card.name))
        {
            match std::env::var("WORTH") {
                Ok(worlds) => worth(card, config, worlds.parse().unwrap()),
                Err(_) => why(card, config),
            }
        }
        return;
    }
    let begun = Instant::now();
    let (next, rows) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((at, card)) = {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    cards.get(at).map(|card| (at, card))
                } {
                    let row = row(card, config);
                    rows.lock().unwrap().insert(at, row);
                }
            });
        }
    });
    let rows: Vec<Row> = rows.into_inner().unwrap().into_values().collect();
    if std::env::var("RATCHET").is_ok() {
        let lines = rows
            .iter()
            .map(|row| Made::of(&row.card.name, &row.hand, &row.table).line() + "\n");
        std::fs::write(ratchet_file(), lines.collect::<String>()).unwrap();
    }
    if let Ok(path) = std::env::var("OUT") {
        let mut out = std::fs::File::create(path).unwrap();
        for row in &rows {
            let seen = |watched: &[Watched]| -> Vec<String> {
                watched
                    .iter()
                    .map(|w| {
                        if w.cast {
                            "cast"
                        } else if w.gone {
                            "gone"
                        } else if w.castable {
                            "held"
                        } else {
                            "-"
                        }
                        .to_owned()
                    })
                    .collect()
            };
            let of = |pick: fn(&Watched) -> &BTreeSet<String>| -> BTreeSet<&String> {
                row.table.iter().flat_map(pick).collect()
            };
            let line = json!({"name": row.card.name, "rank": row.card.rank, "hand": seen(&row.hand), "waits": row.waits, "tags": row.tags,
                "offered": of(|w| &w.offered), "used": of(|w| &w.used)});
            writeln!(out, "{line}").unwrap();
        }
    }
    let castable = |row: &&Row| row.hand.iter().any(|w| w.castable);
    let idle = |row: &Row| !row.hand.iter().any(|w| w.cast);
    let gone = |row: &Row| row.hand.iter().any(|w| w.gone);
    println!(
        "{} cards, {} never castable at these tables, {:.0} s on {threads} threads",
        rows.len(),
        rows.iter().filter(|row| !castable(row)).count(),
        begun.elapsed().as_secs_f64()
    );
    for (title, waiting) in [("Cards", false), ("Cards that wait for a moment", true)] {
        let held: Vec<_> = rows
            .iter()
            .filter(castable)
            .filter(|row| row.waits == waiting)
            .map(|row| (&row.tags, row, idle(row)))
            .collect();
        let unused: Vec<_> = held.iter().filter(|(_, _, idle)| *idle).collect();
        println!(
            "{title}: {} never cast of {} castable ({} of them left the hand another way)",
            unused.len(),
            held.len(),
            unused.iter().filter(|(_, row, _)| gone(row)).count()
        );
        groups(&held, show);
    }
    let all = |pick: fn(&Watched) -> &BTreeSet<String>, row: &Row| -> BTreeSet<String> {
        row.table.iter().flat_map(pick).cloned().collect()
    };
    let acting: Vec<(BTreeSet<String>, BTreeSet<String>, &Row)> = rows
        .iter()
        .map(|row| (all(|w| &w.offered, row), all(|w| &w.used, row), row))
        .filter(|(offered, _, _)| !offered.is_empty())
        .collect();
    let tags: Vec<_> = acting
        .iter()
        .map(|(offered, used, row)| (offered, *row, used.is_empty()))
        .collect();
    println!(
        "Cards with abilities: {} never used one of {} that could",
        tags.iter().filter(|(_, _, idle)| *idle).count(),
        tags.len()
    );
    groups(&tags, show);
    let left: usize = acting
        .iter()
        .filter(|(_, used, _)| !used.is_empty())
        .map(|(offered, used, _)| offered.difference(used).count())
        .sum();
    println!("Beside those, {left} abilities never used on cards that used another");
}
