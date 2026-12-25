//! Goal: verdicts on cards kept between runs under a digest of everything they hang on, so a card is judged again only
//! when something that can change its verdict changed (this is not a test module itself).
//!
//! A verdict hangs on the code of `mtg-cards` and `mtg-core` with their tables (`READ_BACK_VERSION`), the source of the
//! test that judges, `Cargo.lock` and the inputs the test names for the card. The first three name a file of kept
//! verdicts, the inputs a line in it: a change of a card judges that card, a change of the code every card.
//! `MTG_VERDICTS` is `keep` (the default), `fresh` (judge every card, keep nothing) or `compare` (judge every card and
//! fail on a kept verdict that differs); `MTG_VERDICTS_DIR` names another folder than `~/.cache/mtg-check/verdicts`.
//! `mtg-cli` includes this file too.
#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use std::collections::{BTreeSet, HashMap};
use std::fmt::Debug;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use mtg_cards::proposal::ClauseReport;
use mtg_cards::read_backs::{READ_BACK_VERSION, ReadBacks};
use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

/// The files kept of each kind of verdict: as many versions of the code, the newest.
const VERSIONS: usize = 8;

/// The versions of the libraries the code is built with.
const LOCK: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock"));

/// What a run does with the kept verdicts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Takes a kept verdict and keeps a new one.
    Keep,
    /// Judges every card and keeps nothing.
    Fresh,
    /// Judges every card and fails on a kept verdict that differs.
    Compare,
}

impl Mode {
    /// The mode `MTG_VERDICTS` names.
    fn named(word: Option<&str>) -> Mode {
        match word {
            None | Some("" | "keep") => Mode::Keep,
            Some("fresh") => Mode::Fresh,
            Some("compare") => Mode::Compare,
            Some(other) => panic!("MTG_VERDICTS is keep, fresh or compare, not {other}"),
        }
    }
}

/// The known card names, found in what is written on a card: a rule may name a card only by a word of its rules or its
/// printed text, so of all known names those found there are what a verdict hangs on.
pub struct Known<'a> {
    /// The names by the word they open with; a name that opens with none stands under the empty one.
    by_word: HashMap<&'a str, Vec<&'a str>>,
}

/// The letters and digits `text` opens with.
fn first_word(text: &str) -> &str {
    let end = text
        .find(|c: char| !c.is_alphanumeric())
        .unwrap_or(text.len());
    &text[..end]
}

impl<'a> Known<'a> {
    /// The lowercase names of the known cards.
    pub fn new(names: impl IntoIterator<Item = &'a String>) -> Known<'a> {
        let mut by_word: HashMap<&str, Vec<&str>> = HashMap::new();
        for name in names {
            by_word.entry(first_word(name)).or_default().push(name);
        }
        Known { by_word }
    }

    /// The known names in any of `texts` (JSON or plain), one to a line, sorted.
    pub fn found_in(&self, texts: &[&str]) -> String {
        let mut found = BTreeSet::<&str>::new();
        for text in texts {
            let text = text.replace("\\\"", "\"").to_lowercase();
            let bare = self.by_word.get("").into_iter().flatten();
            found.extend(bare.filter(|name| text.contains(**name)));
            let mut inside = false;
            for (at, letter) in text.char_indices() {
                let opens = letter.is_alphanumeric() && !inside;
                inside = letter.is_alphanumeric();
                if opens && let Some(names) = self.by_word.get(first_word(&text[at..])) {
                    found.extend(names.iter().filter(|name| text[at..].starts_with(**name)));
                }
            }
        }
        found.into_iter().collect::<Vec<_>>().join("\n")
    }
}

/// The verdicts read from the file so far and how far it was read.
#[derive(Default)]
struct Held {
    verdicts: HashMap<String, String>,
    read_to: u64,
}

/// The kept verdicts of one kind, shared with every process that judges by the same code.
pub struct Kept {
    kind: String,
    mode: Mode,
    file: Option<PathBuf>,
    held: Mutex<Held>,
    begun: Instant,
    judged: AtomicUsize,
    found: AtomicUsize,
}

/// A digest of `parts`, each apart from the next.
pub fn digest<P: AsRef<[u8]>>(parts: &[P]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        let part = part.as_ref();
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part);
    }
    hasher
        .finalize()
        .iter()
        .take(16)
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// The folder of the kept verdicts; `None` where no cache folder is known.
fn folder() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    if let Some(dir) = var("MTG_VERDICTS_DIR") {
        return Some(dir.into());
    }
    let cache = var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| var("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    Some(cache.join("mtg-check/verdicts"))
}

impl Kept {
    /// The verdicts of `kind`, as the test whose source is `judge` gives them.
    pub fn of(kind: &str, judge: &str) -> Kept {
        let mode = Mode::named(std::env::var("MTG_VERDICTS").ok().as_deref());
        Kept::at(
            folder(),
            kind,
            mode,
            &[READ_BACK_VERSION.as_bytes(), judge.as_bytes(), LOCK],
        )
    }

    /// The verdicts of `kind` in `folder` under the digest of `code`.
    pub fn at(folder: Option<PathBuf>, kind: &str, mode: Mode, code: &[&[u8]]) -> Kept {
        let file = folder.map(|dir| dir.join(format!("{kind}-{}.jsonl", digest(code))));
        Kept {
            kind: kind.to_owned(),
            mode,
            file: file.filter(|_| mode != Mode::Fresh),
            held: Mutex::default(),
            begun: Instant::now(),
            judged: AtomicUsize::new(0),
            found: AtomicUsize::new(0),
        }
    }

    /// The verdict on the card with these inputs: the kept one, or what `judge` finds, which is kept.
    ///
    /// # Panics
    /// When a comparing run finds another verdict than the kept one.
    pub fn verdict<T, P>(&self, card: &str, inputs: &[P], judge: impl FnOnce() -> T) -> T
    where
        T: Serialize + DeserializeOwned + PartialEq + Debug,
        P: AsRef<[u8]>,
    {
        self.under(card, &digest(inputs), judge)
    }

    /// [`Kept::verdict`] under a key made elsewhere.
    fn under<T>(&self, card: &str, key: &str, judge: impl FnOnce() -> T) -> T
    where
        T: Serialize + DeserializeOwned + PartialEq + Debug,
    {
        let kept: Option<T> = self
            .look_up(key)
            .and_then(|json| serde_json::from_str(&json).ok());
        if self.mode == Mode::Keep
            && let Some(kept) = kept
        {
            self.found.fetch_add(1, Ordering::Relaxed);
            return kept;
        }
        self.judged.fetch_add(1, Ordering::Relaxed);
        let begun = Instant::now();
        let verdict = judge();
        if begun.elapsed() >= SLOW {
            self.note(SLOW_CARDS, &format!("{}: {card}", self.kind), begun);
        }
        match kept {
            Some(kept) => assert!(
                kept == verdict,
                "{card}: the kept verdict of {} is {kept:?}, judged again it is {verdict:?}: something the verdict \
                 hangs on is not in its key (tests/it/common/kept.rs)",
                self.kind
            ),
            None => self.keep(key, &verdict),
        }
        verdict
    }

    /// Every kept verdict with its key; none for a run that judges every card.
    fn rows<T: DeserializeOwned>(&self) -> Vec<(String, T)> {
        let (Mode::Keep, Some(file)) = (self.mode, self.file.as_deref()) else {
            return Vec::new();
        };
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.read_on(file);
        held.verdicts
            .iter()
            .filter_map(|(key, json)| Some((key.clone(), serde_json::from_str(json).ok()?)))
            .collect()
    }

    /// How many cards were judged and how many verdicts were found kept.
    pub fn counts(&self) -> (usize, usize) {
        (
            self.judged.load(Ordering::Relaxed),
            self.found.load(Ordering::Relaxed),
        )
    }

    /// The kept verdict under `key`, also one another process kept since the last look.
    fn look_up(&self, key: &str) -> Option<String> {
        let file = self.file.as_deref()?;
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if !held.verdicts.contains_key(key) {
            held.read_on(file);
        }
        held.verdicts.get(key).cloned()
    }

    /// Adds the verdict to the file: one line in one write, so the lines of several processes stay whole.
    fn keep<T: Serialize>(&self, key: &str, verdict: &T) {
        let (Some(file), Ok(json)) = (self.file.as_deref(), serde_json::to_string(verdict)) else {
            return;
        };
        let add = |line: &str| {
            let mut open = OpenOptions::new().append(true).create(true).open(file)?;
            open.write_all(line.as_bytes())
        };
        if !file.exists()
            && let Some(dir) = file.parent()
        {
            let _ = std::fs::create_dir_all(dir);
            forget_old(dir, &self.kind);
        }
        // A verdict that cannot be kept is judged again by the next run.
        let _ = add(&format!("{key} {} {json}\n", digest(&[key, &json])));
    }
}

impl Held {
    /// Reads the whole lines added to `file` since the last look; a line that is not as it was written is no verdict.
    fn read_on(&mut self, file: &Path) {
        let Ok(mut open) = File::open(file) else {
            return;
        };
        if open.metadata().map_or(0, |data| data.len()) <= self.read_to
            || open.seek(SeekFrom::Start(self.read_to)).is_err()
        {
            return;
        }
        let mut bytes = Vec::new();
        if open.read_to_end(&mut bytes).is_err() {
            return;
        }
        let whole = bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |at| at + 1);
        self.read_to += whole as u64;
        for line in bytes[..whole].split(|byte| *byte == b'\n') {
            let Ok(line) = std::str::from_utf8(line) else {
                continue;
            };
            let mut parts = line.splitn(3, ' ');
            if let (Some(key), Some(sum), Some(json)) = (parts.next(), parts.next(), parts.next())
                && digest(&[key, json]) == sum
            {
                self.verdicts.insert(key.to_owned(), json.to_owned());
            }
        }
    }
}

/// Removes the files of `kind` beyond the newest [`VERSIONS`].
fn forget_old(dir: &Path, kind: &str) {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            name.to_str()
                .and_then(|name| name.strip_suffix(".jsonl"))
                .and_then(|name| name.rsplit_once('-'))
                .is_some_and(|(of, _)| of == kind)
        })
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    files.sort();
    let old = files.len().saturating_sub(VERSIONS - 1);
    for (_, path) in &files[..old] {
        let _ = std::fs::remove_file(path);
    }
}

/// The kept read-backs: what the clauses of a card read back as, which several walks ask for.
fn read_backs() -> &'static Kept {
    static KEPT: LazyLock<Kept> = LazyLock::new(|| Kept::of("read-backs", ""));
    &KEPT
}

/// The read-backs of a library while a walk uses them: what is kept is lent to it, what it reads anew is kept.
pub struct Lent<'a> {
    table: &'a ReadBacks,
    begun: Instant,
}

/// Gives `table` every kept read-back until the walk ends.
pub fn lend_read_backs(table: &ReadBacks) -> Lent<'_> {
    table.add(read_backs().rows());
    Lent {
        table,
        begun: Instant::now(),
    }
}

impl Drop for Lent<'_> {
    /// # Panics
    /// When a comparing run read back something else than what is kept.
    fn drop(&mut self) {
        let fresh = self.table.take_fresh();
        if read_backs().mode == Mode::Compare && std::thread::panicking() {
            return;
        }
        if fresh.len() > MOST_OF_A_PART {
            read_backs().note_judging(self.begun);
        }
        for (key, clauses) in fresh {
            let clauses: Vec<ClauseReport> = clauses.to_vec();
            read_backs().under(&key, &key, || clauses);
        }
    }
}

/// A walk that reads back more cards than this read back most of them.
const MOST_OF_A_PART: usize = 100;

/// The file in the folder of the verdicts with the seconds of each test when it last judged most of its cards: the
/// runner sizes its shards by them (`scripts/lib/check-plan.sh`), since a test that found its verdicts kept says nothing
/// about the run that has to judge them.
const JUDGING: &str = "judging-secs";

/// The file beside it with the cards that took [`SLOW`] or longer: where to look when judging grows slow.
const SLOW_CARDS: &str = "slow-cards";

/// A judgement this long holds a core while the others are done.
const SLOW: Duration = Duration::from_secs(5);

impl Kept {
    /// Notes how long the test of this thread took to judge.
    fn note_judging(&self, begun: Instant) {
        if let Some(test) = std::thread::current().name() {
            self.note(JUDGING, test, begun);
        }
    }

    /// Adds the seconds since `begun` for `what` to `file` in the folder of the verdicts.
    fn note(&self, file: &str, what: &str, begun: Instant) {
        let folder = self.file.as_deref().and_then(Path::parent);
        let (Some(folder), Mode::Keep) = (folder, self.mode) else {
            return;
        };
        let line = format!("{what}\t{:.3}\n", begun.elapsed().as_secs_f64());
        let _ = OpenOptions::new()
            .append(true)
            .create(true)
            .open(folder.join(file))
            .and_then(|mut file| file.write_all(line.as_bytes()));
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        let (judged, found) = self.counts();
        if judged > found {
            self.note_judging(self.begun);
        }
        if judged + found > 0 {
            eprintln!(
                "{}: {judged} cards judged, {found} verdicts kept",
                self.kind
            );
        }
    }
}
