//! The checker's cost: reads every Commander-legal card of an Oracle Cards download, compiles each one as `compile --all`
//! does, judges them all as `coverage --all` does (the embedded rules, no stored drafts), then writes every ability of
//! the compiled rules as the checker does (`written_variants`), timing each; prints the totals and the abilities with
//! the most time and the most wordings (`docs/performance.md`, Profile).
//!
//! `checker_cost [download] [shown] [--only compile|judge|write] [--every N] [--setup] [--dump FILE]`, by default the
//! newest `~/.cache/mtg-cli/scryfall/oracle-cards-*.jsonl.gz`, 20 and every phase. `--only` runs one phase (the writers
//! need the compiled rules), `--every N` takes one card in N (a slice for callgrind), `--setup` only loads the cards
//! (the instructions a measurement subtracts), `--dump FILE` writes what the judge found of every card and of each clause
//! of its rules (`scripts/judge-diff.sh`).
#![allow(
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss
)]

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::BufReader;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use flate2::read::GzDecoder;
use mtg_cards::builtin;
use mtg_cards::card::Card;
use mtg_cards::compile::{compile, written_variants};
use mtg_cards::coverage::{CardResult, PreconCard, RulesSource, analyze_with};
use mtg_cards::generated::{Generation, generate};
use mtg_cards::load::Library;
use mtg_cards::proposal::{check_exact, differing};
use mtg_cards::support::{Caps, PrintedCard};
use mtg_import::scryfall::{Legality, cards_jsonl};
use sha2::{Digest, Sha256};

/// One ability written: its time, its wordings, its card and its place on the card.
struct Written {
    time: Duration,
    wordings: usize,
    card: String,
    face: usize,
    index: usize,
}

/// What to run, from the command line.
struct Options {
    file: PathBuf,
    shown: usize,
    only: Option<String>,
    every: usize,
    setup: bool,
    dump: Option<PathBuf>,
}

impl Options {
    fn runs(&self, phase: &str) -> bool {
        self.only.as_deref().is_none_or(|only| only == phase)
    }
}

fn options() -> Options {
    let (mut only, mut every, mut setup, mut dump) = (None, 1, false, None);
    let mut positional = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--only" => only = args.next(),
            "--every" => every = args.next().and_then(|n| n.parse().ok()).unwrap_or(1),
            "--setup" => setup = true,
            "--dump" => dump = args.next().map(PathBuf::from),
            _ => positional.push(arg),
        }
    }
    Options {
        file: positional
            .first()
            .map_or_else(newest_download, PathBuf::from),
        shown: positional.get(1).and_then(|a| a.parse().ok()).unwrap_or(20),
        only,
        every: every.max(1),
        setup,
        dump,
    }
}

fn main() {
    let options = options();
    let reader = BufReader::new(std::fs::File::open(&options.file).expect("a readable download"));
    let printed: Vec<PrintedCard> = cards_jsonl(GzDecoder::new(reader))
        .filter_map(Result::ok)
        .filter(|record| record.legalities.get("commander") == Some(&Legality::Legal))
        .map(|record| mtg_testkit::corpus::printed_card(&record))
        .step_by(options.every)
        .collect();
    let library = builtin::library().expect("the embedded rules load");
    let caps = mtg_engine::caps();
    let names: BTreeSet<String> = printed
        .iter()
        .flat_map(|card| std::iter::once(&card.name).chain(card.faces.iter().map(|f| &f.name)))
        .map(|name| name.to_lowercase())
        .collect();
    let mut line = format!("{} Commander-legal cards", printed.len());
    if options.setup {
        println!("{line} loaded");
        return;
    }
    let (compiled, slowest) = if options.runs("compile") || options.runs("write") {
        let begun = Instant::now();
        let (compiled, slowest) = compile_all(&printed, library, &names);
        let _ = write!(
            line,
            ", {} compiled: compile {:.1} s",
            compiled.len(),
            begun.elapsed().as_secs_f64()
        );
        (compiled, slowest)
    } else {
        (Vec::new(), Vec::new())
    };
    if options.runs("judge") {
        let begun = Instant::now();
        let judged: Vec<PreconCard> = printed
            .iter()
            .cloned()
            .map(|printed| PreconCard {
                printed,
                copies: BTreeMap::new(),
            })
            .collect();
        let report = analyze_with(&judged, library, &caps);
        let _ = write!(
            line,
            ", judging {:.1} s ({} cards judged)",
            begun.elapsed().as_secs_f64(),
            report.cards.len()
        );
        if let Some(path) = &options.dump {
            let lines = dump(&report.cards, &printed, library, &names, &caps);
            std::fs::write(path, lines).expect("a writable dump");
        }
    }
    let mut written = Vec::new();
    if options.runs("write") {
        let begun = Instant::now();
        written = write_all(&compiled);
        let writing = begun.elapsed();
        let wordings: usize = written.iter().map(|w| w.wordings).sum();
        let _ = write!(
            line,
            ", writers {:.1} s for {} abilities ({wordings} wordings, {:.0} us and {:.1} wordings per ability)",
            writing.as_secs_f64(),
            written.len(),
            writing.as_secs_f64() * 1e6 / written.len().max(1) as f64,
            wordings as f64 / written.len().max(1) as f64,
        );
    }
    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    let load: Vec<&str> = load.split_whitespace().take(3).collect();
    println!("{line}; load {}", load.join(" "));
    print_slowest(slowest, written, options.shown);
}

/// Compiles every card the library has no rules file for, as `compile --all` does: the generated rules and the time of
/// each card.
fn compile_all(
    printed: &[PrintedCard],
    library: &Library,
    names: &BTreeSet<String>,
) -> (Vec<Card>, Vec<(Duration, String)>) {
    let mut compiled = Vec::new();
    let mut slowest = Vec::new();
    for card in printed
        .iter()
        .filter(|card| library.card(&card.oracle_id).is_none())
    {
        let started = Instant::now();
        let generation = generate(card, library, names);
        slowest.push((started.elapsed(), card.name.clone()));
        if let Generation::Rules(rules) = generation {
            compiled.push(*rules);
        }
    }
    (compiled, slowest)
}

/// Writes every ability of the compiled rules, timing each.
fn write_all(compiled: &[Card]) -> Vec<Written> {
    let mut written = Vec::new();
    for card in compiled {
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
    written
}

/// What the judge found of each card, in the report's order: its result, a digest of the rules that decide it, and how
/// the proposal checker reads those rules back, clause by clause (the verdict and the wording of each).
fn dump(
    cards: &[CardResult],
    printed: &[PrintedCard],
    library: &Library,
    names: &BTreeSet<String>,
    caps: &Caps,
) -> String {
    let by_id: BTreeMap<&str, &PrintedCard> = printed
        .iter()
        .map(|card| (card.oracle_id.as_str(), card))
        .collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let chunk = cards.len().div_ceil(threads).max(1);
    let parts: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = cards
            .chunks(chunk)
            .map(|part| {
                let by_id = &by_id;
                scope.spawn(move || {
                    part.iter()
                        .map(|card| {
                            dump_card(card, by_id[card.oracle_id.as_str()], library, names, caps)
                        })
                        .collect::<String>()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("a dump thread"))
            .collect()
    });
    parts.concat()
}

/// The lines of one card of [`dump`].
fn dump_card(
    card: &CardResult,
    printed: &PrintedCard,
    library: &Library,
    names: &BTreeSet<String>,
    caps: &Caps,
) -> String {
    let mut out = format!(
        "{} | {} | {:?} {:?} waiting={} blockers={:?}\n",
        card.name, card.oracle_id, card.rules, card.support, card.waiting, card.blockers
    );
    let compiled;
    let rules = match card.rules {
        RulesSource::HandWritten => library.card(&card.oracle_id),
        RulesSource::Draft => library.draft(&card.oracle_id).map(|draft| &draft.card),
        RulesSource::Compiled => {
            compiled = compile(printed).card;
            compiled.as_ref()
        }
        RulesSource::Absent => None,
    };
    let Some(rules) = rules else {
        return out;
    };
    let json = serde_json::to_string(rules).expect("rules serialize");
    let digest = Sha256::digest(json.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
    let _ = writeln!(out, "  rules {digest}");
    for clause in differing(rules, printed) {
        let _ = writeln!(
            out,
            "  differs {} {:?} {:?}",
            clause.face, clause.span, clause.state
        );
    }
    let report = check_exact(&json, printed, library, names, caps);
    let _ = writeln!(
        out,
        "  check {:?} {:?} problems={:?}",
        report.verdict(),
        report
            .support
            .as_ref()
            .map(|record| (record.support, &record.clauses)),
        report.problems
    );
    for clause in &report.clauses {
        let _ = writeln!(
            out,
            "  clause {} {:?} {:?} {:?}",
            clause.face, clause.span, clause.kind, clause.state
        );
    }
    for stray in &report.strays {
        let _ = writeln!(
            out,
            "  stray {} {} {}",
            stray.face, stray.ability, stray.construct
        );
    }
    out
}

fn print_slowest(mut slowest: Vec<(Duration, String)>, mut written: Vec<Written>, shown: usize) {
    if !slowest.is_empty() {
        slowest.sort_by_key(|(time, _)| Reverse(*time));
        println!("\nslowest cards to compile:");
        for (time, name) in slowest.iter().take(shown) {
            println!("{:>9.1} ms  {name}", time.as_secs_f64() * 1e3);
        }
    }
    if written.is_empty() {
        return;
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
