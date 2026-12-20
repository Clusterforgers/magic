//! The checker's costliest abilities: reads every Commander-legal card of an Oracle Cards download, compiles each one
//! as `compile --all` does, judges them all as `coverage --all` does (the embedded rules, no stored drafts), then writes
//! every ability of the compiled rules as the checker does (`written_variants`), timing each; prints the totals and the
//! abilities with the most time and the most wordings (`docs/performance.md`, Profile).
//!
//! `checker_cost [download] [shown]`, by default the newest `~/.cache/mtg-cli/scryfall/oracle-cards-*.jsonl.gz` and 20.
#![allow(
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss
)]

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::io::BufReader;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use flate2::read::GzDecoder;
use mtg_cards::builtin;
use mtg_cards::compile::written_variants;
use mtg_cards::coverage::{PreconCard, analyze_with};
use mtg_cards::generated::{Generation, generate};
use mtg_cards::support::PrintedCard;
use mtg_import::scryfall::{Legality, cards_jsonl};

/// One ability written: its time, its wordings, its card and its place on the card.
struct Written {
    time: Duration,
    wordings: usize,
    card: String,
    face: usize,
    index: usize,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = args.first().map_or_else(newest_download, PathBuf::from);
    let shown: usize = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(20);
    let reader = BufReader::new(std::fs::File::open(&file).expect("a readable download"));
    let printed: Vec<PrintedCard> = cards_jsonl(GzDecoder::new(reader))
        .filter_map(Result::ok)
        .filter(|record| record.legalities.get("commander") == Some(&Legality::Legal))
        .map(|record| mtg_testkit::corpus::printed_card(&record))
        .collect();
    let library = builtin::library().expect("the embedded rules load");
    let names: BTreeSet<String> = printed
        .iter()
        .flat_map(|card| std::iter::once(&card.name).chain(card.faces.iter().map(|f| &f.name)))
        .map(|name| name.to_lowercase())
        .collect();

    let begun = Instant::now();
    let mut compiled = Vec::new();
    let mut slowest: Vec<(Duration, String)> = Vec::new();
    for card in printed
        .iter()
        .filter(|card| library.card(&card.oracle_id).is_none())
    {
        let started = Instant::now();
        let generation = generate(card, library, &names);
        slowest.push((started.elapsed(), card.name.clone()));
        if let Generation::Rules(rules) = generation {
            compiled.push(rules);
        }
    }
    let compile = begun.elapsed();

    let begun = Instant::now();
    let judged: Vec<PreconCard> = printed
        .iter()
        .cloned()
        .map(|printed| PreconCard {
            printed,
            copies: BTreeMap::new(),
        })
        .collect();
    let report = analyze_with(&judged, library, &mtg_engine::caps());
    let coverage = begun.elapsed();

    let begun = Instant::now();
    let mut written = Vec::new();
    for card in &compiled {
        let mut index = 0;
        let mut last_face = 0;
        for (face, ability) in card.abilities() {
            if face != last_face {
                (index, last_face) = (0, face);
            }
            let started = Instant::now();
            let wordings = written_variants(ability).len();
            written.push(Written {
                time: started.elapsed(),
                wordings,
                card: card.name.clone(),
                face,
                index,
            });
            index += 1;
        }
    }
    let writing = begun.elapsed();

    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    let load: Vec<&str> = load.split_whitespace().take(3).collect();
    let wordings: usize = written.iter().map(|w| w.wordings).sum();
    println!(
        "{} Commander-legal cards, {} compiled: compile {:.1} s, coverage {:.1} s ({} cards judged), writers {:.1} s for \
         {} abilities ({wordings} wordings, {:.0} us and {:.1} wordings per ability); load {}",
        printed.len(),
        compiled.len(),
        compile.as_secs_f64(),
        coverage.as_secs_f64(),
        report.cards.len(),
        writing.as_secs_f64(),
        written.len(),
        writing.as_secs_f64() * 1e6 / written.len().max(1) as f64,
        wordings as f64 / written.len().max(1) as f64,
        load.join(" ")
    );
    slowest.sort_by_key(|(time, _)| Reverse(*time));
    println!("\nslowest cards to compile:");
    for (time, name) in slowest.iter().take(shown) {
        println!("{:>9.1} ms  {name}", time.as_secs_f64() * 1e3);
    }
    let total: Duration = written.iter().map(|w| w.time).sum();
    written.sort_by_key(|w| Reverse(w.time));
    println!("\nabilities with the most writer time (share of all writer time):");
    for w in written.iter().take(shown) {
        print_written(w, total);
    }
    written.sort_by_key(|w| Reverse(w.wordings));
    println!("\nabilities with the most wordings:");
    for w in written.iter().take(shown) {
        print_written(w, total);
    }
}

fn print_written(w: &Written, total: Duration) {
    println!(
        "{:>9.1} ms {:>5.2}% {:>7} wordings  {} (face {}, ability {})",
        w.time.as_secs_f64() * 1e3,
        w.time.as_secs_f64() * 100.0 / total.as_secs_f64().max(1e-9),
        w.wordings,
        w.card,
        w.face,
        w.index
    );
}

/// The newest Oracle Cards download in the cache.
fn newest_download() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME is set");
    let dir = PathBuf::from(home).join(".cache/mtg-cli/scryfall");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("the Scryfall cache")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("oracle-cards-") && n.ends_with(".jsonl.gz"))
        })
        .collect();
    files.sort();
    files
        .pop()
        .expect("an Oracle Cards download in ~/.cache/mtg-cli/scryfall")
}
