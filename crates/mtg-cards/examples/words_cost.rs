//! Times the wordings of every ability of the corpus and the drafts and fingerprints them, so a change to the writers
//! shows what it costs and whether any set of wordings changed.
//!
//! `cargo run --release -p mtg-cards --example words_cost -- OUT.tsv [--limit SECONDS] [--jobs N] [--only SLUG,SLUG] [--table | --asked | --words]`
//!
//! `--table` times the words the table shows (`rules_words`) instead of every wording, `--asked` the clauses its questions
//! mark in them (`asked_clause` for every effect of its first and second level).
//!
//! `--words` writes the words the table shows themselves after the milliseconds, for a comparison of two versions of
//! the writer.
//!
//! Each line of `OUT.tsv` otherwise: card, face and ability; milliseconds; wordings; distinct wordings; the hash of the sorted
//! distinct wordings; the hash of the distinct wordings in the order written; the work it took (abilities written anew
//! and their wordings). An ability over the limit, or whose
//! process dies, has `over` or `died` for its wordings.
#![allow(clippy::print_stdout)]

use std::collections::HashSet;
use std::error::Error;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use mtg_cards::ability::Ability;
use mtg_cards::compile::{AskedPlace, asked_clause, rules_words, written_within};
use mtg_cards::effect::branches;
use sha2::{Digest, Sha256};

/// One ability to write: where it stands and its JSON.
struct Job {
    place: String,
    json: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--worker") {
        work(mode(&args));
        return Ok(());
    }
    let value = |name: &str| {
        let at = args.iter().position(|arg| arg == name)?;
        args.get(at + 1).cloned()
    };
    let out = args.first().ok_or("name the output file")?;
    let limit = value("--limit").map_or(Ok(60), |v| v.parse())?;
    let jobs = value("--jobs").map_or(Ok(4), |v| v.parse())?;
    let only = value("--only");
    let table = mode(&args);
    let abilities = abilities(only.as_deref())?;
    let next = AtomicUsize::new(0);
    let lines = Mutex::new(vec![String::new(); abilities.len()]);
    std::thread::scope(|scope| {
        let runs: Vec<_> = (0..jobs)
            .map(|_| {
                scope.spawn(|| run(&abilities, &next, &lines, Duration::from_secs(limit), table))
            })
            .collect();
        for run in runs {
            run.join().map_err(|_| "a run panicked")??;
        }
        Ok::<(), Box<dyn Error>>(())
    })?;
    let lines = lines.into_inner().unwrap_or_else(PoisonError::into_inner);
    std::fs::write(out, lines.concat())?;
    Ok(())
}

/// The flag that says what is timed, every wording without one.
fn mode(args: &[String]) -> Option<&'static str> {
    ["--table", "--asked", "--words"]
        .into_iter()
        .find(|flag| args.iter().any(|arg| arg == flag))
}

/// The clauses the questions of `ability` mark in its words, "-" where none is found.
fn clauses(ability: &Ability) -> Vec<String> {
    let Some(words) = rules_words(ability) else {
        return Vec::new();
    };
    let words = words.replace('~', "Seer");
    let mut paths = Vec::new();
    for (at, effect) in ability.effects().iter().enumerate() {
        paths.push(vec![at]);
        for (branch, list) in branches(effect).iter().enumerate() {
            paths.extend((0..list.len()).map(|inner| vec![at, branch, inner]));
        }
    }
    let marked = |path: &Vec<usize>| {
        asked_clause(ability, AskedPlace::Effect(path), "Seer", &words)
            .map_or_else(|| "-".to_owned(), |span| format!("{path:?} {span:?}"))
    };
    paths.iter().map(marked).collect()
}

/// Every ability of the corpus and the drafts, each JSON once, or those of the cards in `only`.
fn abilities(only: Option<&str>) -> Result<Vec<Job>, Box<dyn Error>> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut jobs = Vec::new();
    let mut seen = HashSet::new();
    for dir in ["mtg-cards/cards", "mtg-cli/drafts"] {
        let mut files: Vec<_> = std::fs::read_dir(crates.join(dir))?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
            .collect();
        files.sort();
        for path in files {
            let slug = path.file_stem().unwrap_or_default().to_string_lossy();
            if only.is_some_and(|only| !only.split(',').any(|name| name == slug)) {
                continue;
            }
            let text = std::fs::read_to_string(&path)?;
            let card: serde_json::Value = serde_json::from_str(&text)?;
            for (face, value) in card["faces"].as_array().into_iter().flatten().enumerate() {
                let abilities = value["abilities"].as_array().into_iter().flatten();
                for (index, ability) in abilities.enumerate() {
                    let json = ability.to_string();
                    if seen.insert(json.clone()) {
                        jobs.push(Job {
                            place: format!("{dir}/{slug}#{face}.{index}"),
                            json,
                        });
                    }
                }
            }
        }
    }
    Ok(jobs)
}

/// A worker process and the lines it prints.
struct Worker {
    child: Child,
    input: ChildStdin,
    answers: Receiver<String>,
}

impl Worker {
    fn start(table: Option<&'static str>) -> std::io::Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--worker")
            .args(table)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input = child
            .stdin
            .take()
            .ok_or_else(|| std::io::Error::other("no input"))?;
        let output = child
            .stdout
            .take()
            .ok_or_else(|| std::io::Error::other("no output"))?;
        let (send, answers) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            input,
            answers,
        })
    }

    fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Hands abilities to one worker process at a time, a new one after each that is stopped.
fn run(
    jobs: &[Job],
    next: &AtomicUsize,
    lines: &Mutex<Vec<String>>,
    limit: Duration,
    table: Option<&'static str>,
) -> std::io::Result<()> {
    let mut worker = Worker::start(table)?;
    loop {
        let at = next.fetch_add(1, Ordering::Relaxed);
        let Some(job) = jobs.get(at) else {
            worker.stop();
            return Ok(());
        };
        let _ = writeln!(worker.input, "{}", job.json);
        let (answer, failed) = match worker.answers.recv_timeout(limit) {
            Ok(answer) => (answer, false),
            Err(RecvTimeoutError::Timeout) => (format!("{}\tover\t\t\t", limit.as_millis()), true),
            Err(RecvTimeoutError::Disconnected) => ("0\tdied\t\t\t".to_owned(), true),
        };
        if failed {
            std::mem::replace(&mut worker, Worker::start(table)?).stop();
        }
        let mut lines = lines.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(line) = lines.get_mut(at) {
            *line = format!("{}\t{answer}\n", job.place);
        }
    }
}

/// The worker: an ability per line in, its measure per line out.
fn work(table: Option<&'static str>) {
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let Ok(ability) = serde_json::from_str::<Ability>(&line) else {
            println!("0\tunread\t\t\t");
            continue;
        };
        let start = Instant::now();
        if table == Some("--words") {
            let words = rules_words(&ability).unwrap_or_else(|| "-".to_owned());
            let ms = start.elapsed().as_secs_f64() * 1e3;
            println!("{ms:.2}\t{}", words.replace('\n', " / "));
            continue;
        }
        let (texts, work) = match table {
            Some("--table") => (rules_words(&ability).into_iter().collect(), 0),
            Some(_) => (clauses(&ability), 0),
            None => written_within(&ability, usize::MAX),
        };
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let mut seen = HashSet::new();
        let mut distinct: Vec<&str> = texts.iter().map(String::as_str).collect();
        distinct.retain(|text| seen.insert(*text));
        let ordered = hash(&distinct);
        distinct.sort_unstable();
        let sorted = hash(&distinct);
        println!(
            "{ms:.2}\t{}\t{}\t{sorted}\t{ordered}\t{work}",
            texts.len(),
            distinct.len()
        );
    }
}

fn hash(texts: &[&str]) -> String {
    let mut hash = Sha256::new();
    for text in texts {
        hash.update(text.as_bytes());
        hash.update([0]);
    }
    let mut said = String::new();
    for byte in &hash.finalize()[..8] {
        let _ = write!(said, "{byte:02x}");
    }
    said
}
