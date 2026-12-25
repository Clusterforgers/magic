//! The cost of reading the waiting drafts back, as the read lists of the server ask it: the drafts of `drafts/` with the
//! records committed beside them, every one pending, over the embedded rules. Prints the processor seconds of the two
//! lists (`GET /api/reads` and `GET /api/reads/bulk`), which one thread would take, and the drafts that take most of them
//! (`docs/performance.md`, Judging); then what a server that finds the read-backs in its database still works out: the
//! decision on each card, and the report of a deck of a hundred of them once they are decided.
//!
//! `read_cost [--only SLUG,SLUG] [--every N] [--setup] [--shown N] [--dump FILE] [--seconds S]`: after S seconds (50) the drafts still being
//! read are named with their time so far and the run ends without totals; `--every` takes one draft in N, `--setup` only loads the
//! drafts (what an instruction count subtracts), `--dump` writes every verdict.
#![allow(
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss
)]

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use mtg_cards::builtin;
use mtg_cards::card::Card;
use mtg_cards::deck::{CardFacts, DeckLine, DeckZone, deck_report, differs_of};
use mtg_cards::load::Library;
use mtg_cards::support::read_hash;
use mtg_cards::wording::bulk_candidate;
use mtg_cards::{Caps, DraftRules, PrintedCard, ReadState};
use mtg_cli::drafts::{DraftMeta, embedded, embedded_meta, par_map};
use mtg_core::color::ColorSet;
use mtg_import::scryfall::cards;

/// A read-back is many small texts: this allocator takes about a fifth off its processor time (`docs/performance.md`, Cards to read).
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The number that follows `name` on the command line.
fn number(name: &str) -> Option<usize> {
    value(name)?.parse().ok()
}

/// What follows `name` on the command line.
fn value(name: &str) -> Option<String> {
    let mut args = std::env::args().skip_while(|arg| arg != name);
    args.nth(1)
}

/// The drafts being read now, with when each began.
static UNDER_WAY: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());

/// The milliseconds of each draft read so far.
static DONE: Mutex<Vec<(u128, String)>> = Mutex::new(Vec::new());

/// Ends the run after `seconds`, naming the drafts that hold it and the slowest ones done.
fn stop_after(seconds: usize, shown: usize) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(seconds as u64));
        let mut done = DONE.lock().unwrap();
        println!("stopped after {seconds} s with {} drafts read", done.len());
        for (name, begun) in UNDER_WAY.lock().unwrap().iter() {
            println!("{:>9} ms so far  {name}", begun.elapsed().as_millis());
        }
        println!(
            "{} ms in all of the others",
            done.iter().map(|(ms, _)| ms).sum::<u128>()
        );
        done.sort_by_key(|(ms, _)| Reverse(*ms));
        for (ms, name) in done.iter().take(shown) {
            println!("{ms:>9} ms  {name}");
        }
        std::process::exit(1);
    });
}

/// The stored row of the draft `slug` as the server reads it, with its card.
fn row(slug: &str, text: &str) -> (PrintedCard, DraftRules) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("drafts/fixtures");
    let record = std::fs::read_to_string(dir.join(format!("{slug}.json"))).expect("a record");
    let record = cards(format!("[{record}]").as_bytes())
        .next()
        .expect("one record")
        .expect("a record that imports");
    let printed = mtg_testkit::corpus::printed_card(&record);
    let card: Card = serde_json::from_str(text).expect("a draft that parses");
    let meta = embedded_meta()
        .binary_search_by_key(&slug, |(name, _)| *name)
        .map_or_else(
            |_| DraftMeta::default(),
            |at| DraftMeta::parse(embedded_meta()[at].1),
        );
    let row = DraftRules {
        oracle_id: printed.oracle_id.clone(),
        read_hash: read_hash(&printed, &card),
        rules: serde_json::to_value(&card).expect("rules serialize"),
        read: ReadState::Pending,
        forge: meta.source.as_deref() == Some("forge") && meta.oracle_matches,
        differs: meta.differs,
        proof: meta.proof,
    };
    (printed, row)
}

/// Times the decisions of `library`, which holds the read-backs and nothing else, and the reports of decks of `cards`.
fn held(library: &Library, cards: &[PrintedCard], caps: &Caps) {
    let begun = Instant::now();
    for card in cards {
        library.assemble(card, caps);
        library.draft_state(card, caps);
    }
    let decided = begun.elapsed().as_secs_f64();
    let facts: BTreeMap<String, CardFacts> = cards
        .iter()
        .map(|card| {
            let facts = CardFacts {
                printed: card.clone(),
                color_identity: ColorSet::default(),
                legalities: BTreeMap::new(),
            };
            (card.oracle_id.clone(), facts)
        })
        .collect();
    let decks: Vec<Vec<DeckLine>> = cards
        .chunks(100)
        .map(|cards| {
            let line = |card: &PrintedCard| DeckLine {
                zone: DeckZone::Main,
                oracle_id: card.oracle_id.clone(),
                count: 1,
            };
            cards.iter().map(line).collect()
        })
        .collect();
    let begun = Instant::now();
    for deck in &decks {
        deck_report("freeform", deck, &facts, library, caps);
    }
    println!(
        "with the read-backs held: {} cards decided in {decided:.2} s, {} deck reports in {:.3} s (one thread)",
        cards.len(),
        decks.len(),
        begun.elapsed().as_secs_f64()
    );
}

fn main() {
    let every = number("--every").unwrap_or(1).max(1);
    let only = value("--only");
    let named =
        |slug: &str| (only.as_ref()).is_none_or(|only| only.split(',').any(|it| it == slug));
    let chosen: Vec<&(&str, &str)> = embedded()
        .iter()
        .filter(|(slug, _)| named(slug))
        .step_by(every)
        .collect();
    let read = par_map(&chosen, |(slug, text)| row(slug, text));
    let (printed, rows): (Vec<PrintedCard>, Vec<DraftRules>) = read.into_iter().unzip();
    let started = Instant::now();
    let base = builtin::library().expect("the embedded rules load");
    let (library, left_out) = base.with_drafts(&rows);
    println!(
        "{} drafts loaded in {:.1} s, {} left out",
        rows.len(),
        started.elapsed().as_secs_f64(),
        left_out.len()
    );
    if std::env::args().any(|arg| arg == "--setup") {
        return;
    }
    let caps = mtg_engine::caps();
    // One draft at a time on each core: the sums below are processor time, what one thread would take.
    stop_after(
        number("--seconds").unwrap_or(50),
        number("--shown").unwrap_or(20),
    );
    let begun = Instant::now();
    let judged = par_map(&printed, |card| {
        let begun = Instant::now();
        UNDER_WAY.lock().unwrap().insert(card.name.clone(), begun);
        let state = library.draft_state(card, &caps);
        let answered = begun.elapsed();
        let begun = Instant::now();
        let differs = differs_of(&library, card, &caps);
        let listed = begun.elapsed();
        let begun = Instant::now();
        let bulk = library
            .draft(&card.oracle_id)
            .filter(|draft| draft.differs && state == Some(ReadState::Pending))
            .and_then(|_| bulk_candidate(&library.draft_reads_back(card, &caps)));
        let bulked = begun.elapsed();
        let line = format!("{} | {state:?} | {differs:?} | {bulk:?}\n", card.name);
        UNDER_WAY.lock().unwrap().remove(&card.name);
        let took = (answered + listed + bulked).as_millis();
        DONE.lock().unwrap().push((took, card.name.clone()));
        let waits = state == Some(ReadState::Pending);
        ((answered, listed, bulked), waits, line)
    });
    let wall = begun.elapsed().as_secs_f64();
    let waiting = judged.iter().filter(|(_, waits, _)| *waits).count();
    let dump: String = judged.iter().map(|(_, _, line)| line.as_str()).collect();
    let mut times: Vec<(Duration, Duration, Duration, &str)> = (judged.iter().zip(&printed))
        .map(|(((answered, listed, bulked), _, _), card)| {
            (*answered, *listed, *bulked, card.name.as_str())
        })
        .collect();
    let sum = |pick: fn(&(Duration, Duration, Duration, &str)) -> Duration| {
        times.iter().map(pick).sum::<Duration>().as_secs_f64()
    };
    println!(
        "{waiting} wait for a read: their state {:.1} s, their differing clauses {:.1} s, the bulk list {:.1} s ({wall:.1} s on every core)",
        sum(|t| t.0),
        sum(|t| t.1),
        sum(|t| t.2)
    );
    times.sort_by_key(|t| Reverse(t.0 + t.1 + t.2));
    for (answered, listed, bulked, name) in times.iter().take(number("--shown").unwrap_or(20)) {
        println!(
            "{:>9.1} {:>9.1} {:>9.1} ms  {name}",
            answered.as_secs_f64() * 1e3,
            listed.as_secs_f64() * 1e3,
            bulked.as_secs_f64() * 1e3
        );
    }
    held(&base.with_drafts(&rows).0, &printed, &caps);
    if let Some(path) = value("--dump") {
        std::fs::write(path, dump).expect("a writable dump");
    }
}
