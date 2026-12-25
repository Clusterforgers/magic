//! What holds each draft back: checks every draft of `drafts/` as the draft tests do and prints a line for each clause
//! that is not read back (draft, how many such clauses it has, state, printed clause, nearest wording or the construct
//! without a writer, the ability as JSON), then a line for each draft the checker accepts.
//!
//! `draft_gaps [--out FILE] [--all] [--reach] [--from FILE] [--dir DIR] [--words FILE] [SLUG...]`: every draft or those named; `--from` names a file with one
//! slug a line, `--all` adds the shortest wordings of each ability whose clause is not read back, `--reach` a line with
//! where the writer toward a clause stops: the words after the last whole step up to the last one said, those that
//! follow, and the step no words were found for, `--dir` another folder laid out as `drafts/`, such as cards of the
//! corpus with their fixtures, `--words` a table of small wordings in place of the built-in `czc_words.txt`. With `--out` each draft is written as it is done, and the error output names every draft
//! that takes over ten seconds, those still under way once a minute.
#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::unwrap_used,
    clippy::expect_used
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use mtg_cards::ability::Ability;
use mtg_cards::builtin;
use mtg_cards::card::Card;
use mtg_cards::compile::{clx_walk, czc_try_words, written_variants};
use mtg_cards::proposal::{ClauseState, Report, Verdict, check, check_exact};
use mtg_cards::validate::named_cards;
use mtg_cli::drafts::{DraftMeta, par_map};
use mtg_import::scryfall::cards;
use mtg_testkit::corpus::printed_card;

/// The most wordings `--all` prints of an ability, the shortest first.
const MOST: usize = 512;

/// What to print beside the clauses.
#[derive(Clone, Copy, Default)]
struct Extra {
    /// The shortest wordings of an ability.
    all: bool,
    /// Where the writer toward the clause stops.
    reach: bool,
}

/// Where the writer toward a clause stops, as a line.
fn reach_line(ability: &Ability, clause: &str) -> String {
    let bare = clause.split_once(" \u{2014} ").map(|(_, bare)| bare);
    let walks = [Some(clause), bare]
        .into_iter()
        .flatten()
        .map(|text| clx_walk(ability, text));
    let (says, reach) = walks
        .max_by_key(|(says, reach)| (*says, reach.whole, reach.far))
        .unwrap_or_default();
    let words = |from: usize, to: usize| {
        let to = to.min(reach.words.len());
        reach.words[from.min(to)..to].join(" ")
    };
    format!(
        "\t@{says}\t{}\t{}\t{}\t{}\n",
        words(0, reach.whole),
        words(reach.whole, reach.far),
        words(reach.far, reach.far + 12),
        reach.next
    )
}

/// The lines of a report: one for each clause that is not read back, or one for an accepted draft.
fn lines(slug: &str, report: &Report, extra: Extra) -> String {
    let mut out = String::new();
    if report.verdict() == Verdict::Accepted {
        let status = report.rules.as_ref().map(|card| card.impl_status);
        let _ = writeln!(out, "{slug}\t0\tAccepted\t{status:?}\t\t");
    }
    for problem in &report.problems {
        let _ = writeln!(out, "{slug}\t0\tInvalid\t{problem}\t\t");
    }
    for stray in &report.strays {
        let _ = writeln!(out, "{slug}\t0\tStray\t\t{}\t", stray.construct);
    }
    let open: Vec<_> = report
        .clauses
        .iter()
        .filter(|clause| !matches!(clause.state, ClauseState::Reads { .. }))
        .collect();
    for clause in &open {
        let (state, ability, found) = match &clause.state {
            ClauseState::Unwritten { ability, construct } => {
                ("Unwritten", Some(ability), construct.as_str())
            }
            ClauseState::Differs { ability, written } => {
                ("Differs", Some(ability), written.as_str())
            }
            ClauseState::Manual { reason } => ("Manual", None, reason.as_str()),
            _ => ("Open", None, ""),
        };
        let card = report.rules.as_ref();
        // The completed rules put the abilities in printed order: the one named is found by its place in the file.
        let ability = ability.and_then(|&at| {
            let face = card?.faces.get(clause.face)?;
            face.abilities.get(at)
        });
        let json = ability.map_or(String::new(), |ability| {
            serde_json::to_string(ability).unwrap_or_default()
        });
        let _ = writeln!(
            out,
            "{slug}\t{}\t{state}\t{}\t{}\t{json}",
            open.len(),
            clause.text.replace('\n', "\\n"),
            found.replace('\n', "\\n").replace('\t', " "),
        );
        if let (true, Some(ability)) = (extra.reach, ability) {
            let text = if matches!(ability, Ability::Spell { .. }) {
                let of_face = open.iter().filter(|other| other.face == clause.face);
                of_face
                    .map(|other| other.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                clause.text.clone()
            };
            out.push_str(&reach_line(ability, &text));
        }
        if let (true, Some(ability)) = (extra.all, ability) {
            let mut texts = written_variants(ability);
            texts.sort_by_key(String::len);
            for text in texts.iter().take(MOST) {
                let _ = writeln!(out, "\t{}", text.replace('\n', "\\n"));
            }
        }
    }
    out
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("drafts");
    let (mut out, mut extra, mut slugs) = (None, Extra::default(), Vec::new());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => out = args.next(),
            "--all" => extra.all = true,
            "--reach" => extra.reach = true,
            "--dir" => dir = args.next().expect("a folder").into(),
            "--words" => {
                let file = args.next().expect("a file of small wordings");
                czc_try_words(&std::fs::read_to_string(file).unwrap()).unwrap();
            }
            "--from" => {
                let text = std::fs::read_to_string(args.next().expect("a file")).unwrap();
                slugs.extend(text.split_whitespace().map(str::to_owned));
            }
            _ => slugs.push(arg),
        }
    }
    let every: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|end| end == "json"))
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    let read = |slug: &String| {
        let text = std::fs::read_to_string(dir.join(format!("{slug}.json"))).unwrap();
        let record = std::fs::read_to_string(dir.join(format!("fixtures/{slug}.json"))).unwrap();
        let meta =
            std::fs::read_to_string(dir.join(format!("meta/{slug}.json"))).unwrap_or_default();
        let record = cards(format!("[{record}]").as_bytes())
            .next()
            .unwrap()
            .unwrap();
        (text, printed_card(&record), DraftMeta::parse(&meta))
    };
    let library = builtin::library().unwrap();
    let mut names: BTreeSet<String> = mtg_cli::w2a_promote::w2a_known_names(library);
    for slug in &every {
        let (text, printed, _) = read(slug);
        names.insert(printed.name.to_lowercase());
        names.extend(printed.faces.iter().map(|face| face.name.to_lowercase()));
        if let Ok(card) = serde_json::from_str::<Card>(&text) {
            names.extend(named_cards(&card).iter().map(|name| name.to_lowercase()));
        }
    }
    let mut wanted = if slugs.is_empty() { every } else { slugs };
    wanted.sort();
    let caps = mtg_engine::caps();
    let file = out.map(|file| Mutex::new(std::fs::File::create(file).unwrap()));
    let open: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());
    let done = AtomicBool::new(false);
    let one = |slug: &String| {
        let started = Instant::now();
        open.lock().unwrap().insert(slug.clone(), started);
        let (text, printed, meta) = read(slug);
        let checker = if meta.source.as_deref() == Some("forge") {
            check_exact
        } else {
            check
        };
        let found = lines(
            slug,
            &checker(&text, &printed, library, &names, &caps),
            extra,
        );
        let spent = started.elapsed();
        if spent.as_secs() >= 10 {
            eprintln!("{slug}: {} s", spent.as_secs());
        }
        open.lock().unwrap().remove(slug.as_str());
        match &file {
            Some(file) => file.lock().unwrap().write_all(found.as_bytes()).unwrap(),
            None => print!("{found}"),
        }
    };
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for second in 1_u64.. {
                std::thread::sleep(std::time::Duration::from_secs(1));
                if done.load(Ordering::Relaxed) {
                    break;
                }
                if second % 60 == 0 {
                    for (slug, started) in open.lock().unwrap().iter() {
                        if started.elapsed().as_secs() >= 10 {
                            eprintln!("{slug}: under way for {} s", started.elapsed().as_secs());
                        }
                    }
                }
            }
        });
        par_map(&wanted, one);
        done.store(true, Ordering::Relaxed);
    });
}
