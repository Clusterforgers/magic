//! Plays whole Commander games of bots and writes each as a protocol a judge can read (`docs/testing.md`,
//! Judged games): `judge_record <folder> [first] [last] [--turns N] [--level easy|normal|hard]`. For each game it writes
//! `game-<n>.md` (what happened, step by step, with what changed on the table) and `cards-<n>.md` (the printed text of
//! every card that left a library). `--decks` prints the tables and plays nothing, `--names` every card of them, as the
//! fixture `tests/fixtures/judge_tables.tsv` holds some. Games 1 to 24 are the first round's,
//! 25 to 72 the second's with decks of one kind each, 73 to 120 the third's: eight duels, eight Two-Headed Giants and
//! pods of precon-shaped decks. From game 25 on one seat (the game's number modulo the seats) draws some of its plays.
//! `--lists <folder> [--seats N]` plays the decks of a folder of plain lists instead, one file a deck, and writes only
//! outside the repository. `--tables pod*16,giant*4,duel*4` with lists plays that many games of each kind and numbers
//! them from `first` on, and `--support` prints how well the engine plays each card of the tables.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::expect_used)]

mod record;

use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use mtg_testkit::brain::Level;
use record::{Table, decks, lists};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let named = |name: &str| {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|at| args.get(at + 1))
            .cloned()
    };
    let plain: Vec<&String> = args
        .iter()
        .take_while(|arg| !arg.starts_with("--"))
        .collect();
    let number =
        |at: usize, default: usize| plain.get(at).map_or(default, |text| text.parse().unwrap());
    let from = named("--lists");
    let first = number(1, 1);
    let folder = plain.first().map(Path::new);
    let tables = if let Some(from) = &from {
        for path in [Some(Path::new(from)), folder].into_iter().flatten() {
            if lists::in_repository(path) {
                return Err(format!(
                    "{} is in the repository: decks people built and their records stay outside",
                    path.display()
                ));
            }
        }
        let decks = lists::folder(Path::new(from))?;
        if let Some(kinds) = named("--tables") {
            let tables = record::of_kinds(&decks, &lists::kinds(&kinds)?, first);
            return run(&args, folder, &tables, false);
        }
        let seats = named("--seats").map_or(lists::SEATED, |text| text.parse().unwrap());
        // Without a last game every deck plays once.
        let once = decks.len().div_ceil(seats.clamp(1, decks.len()));
        record::of_lists(&decks, seats, number(2, once.max(first)))
    } else {
        record::rounds(number(2, 24))
    };
    run(
        &args,
        folder,
        tables.get(first - 1..).unwrap_or(&[]),
        from.is_none(),
    )
}

/// Plays `tables`, or prints them where `args` ask for that; `whole` asks each deck for the size of a Commander deck.
fn run(
    args: &[String],
    folder: Option<&Path>,
    tables: &[Table],
    whole: bool,
) -> Result<(), String> {
    let named = |name: &str| {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|at| args.get(at + 1))
    };
    if args.iter().any(|arg| arg == "--names") {
        for table in tables {
            print!("{}", record::table_lines(table));
        }
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--support") {
        let decks = tables.iter().flat_map(|table| &table.decks);
        let cards: BTreeSet<&String> = decks
            .flat_map(|deck| deck.commanders.iter().chain(&deck.cards))
            .collect();
        for name in cards {
            println!("{:?}\t{name}", decks::support(name));
        }
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--decks") {
        show(tables, whole);
        return Ok(());
    }
    let turns = named("--turns").map_or(u32::MAX, |text| text.parse().unwrap());
    let level = match named("--level").map(String::as_str) {
        Some("easy") => Level::Easy,
        Some("hard") => Level::Hard,
        _ => Level::Normal,
    };
    let folder = folder.ok_or("judge_record <folder> [first] [last]")?;
    write(folder, tables, turns, level);
    Ok(())
}

/// Plays the tables, a few at a time, and writes the files of each.
fn write(folder: &Path, tables: &[Table], turns: u32, level: Level) {
    std::fs::create_dir_all(folder).unwrap();
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(table) = tables.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let (game, started) = (table.number, Instant::now());
                    let record = record::play(table, turns, level);
                    println!(
                        "game {game}: {}, {} lines, {} s",
                        record.end,
                        record.protocol.lines().count(),
                        started.elapsed().as_secs()
                    );
                    for gap in &record.gaps {
                        println!("game {game}: no words for {gap}");
                    }
                    let file = |kind: &str| folder.join(format!("{kind}-{game:02}.md"));
                    std::fs::write(file("game"), record.protocol).unwrap();
                    std::fs::write(file("cards"), record.cards).unwrap();
                }
            });
        }
    });
}

/// Prints who plays what; `whole` asks each deck for the size of a Commander deck.
fn show(tables: &[Table], whole: bool) {
    let mut seen = HashSet::new();
    for table in tables {
        for deck in &table.decks {
            let fresh = decks::fresh(deck, &seen);
            seen.extend(deck.commanders.iter().chain(&deck.cards).cloned());
            println!(
                "{}\t{}\t{}\treplaced {}\tunseen {fresh}",
                table.number,
                deck.name,
                deck.commanders.join(" + "),
                deck.replaced.len()
            );
            let size = deck.commanders.len() + deck.cards.len();
            assert!(!whole || size == 100, "{}", deck.name);
        }
    }
}
