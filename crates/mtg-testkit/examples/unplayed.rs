//! Which of the most played cards a bot never uses: `unplayed [cards] [config] [threads]` holds each card in hand at five
//! tables (`mtg_testkit::unplayed`), lays each permanent on the table at the same five, and lists by what the rules do
//! how many cards were never cast and how many abilities never used where they could be. `SHOW=n` names n cards of each
//! group, `OUT=<file>` writes one JSON line a card.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::pedantic)]

#[allow(dead_code)]
mod config;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_testkit::brain::{Level, SeatBrain, brain};
use mtg_testkit::corpus;
use mtg_testkit::unplayed::{
    Place, Printed, STANDS, Watched, by_tag, popular, stays, table, tags, waits, watch,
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

fn row(card: &Printed, config: &str) -> Row {
    let seat = |at: u64, seed: u64| -> Box<dyn SeatBrain> {
        match config::named(config) {
            Some(config) if at == 0 => config::make(&config, seed, PlayerId(0)),
            _ => brain(Level::Normal, seed, PlayerId(at), false),
        }
    };
    let definition = corpus::card(&card.name).unwrap();
    let play = |place: Place| -> Vec<Watched> {
        let tables = STANDS
            .iter()
            .filter_map(|stand| table(card, *stand, place).ok());
        tables
            .filter_map(|table| watch(table, &card.name, &mut [seat(0, 1), seat(1, 2)]))
            .collect()
    };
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
