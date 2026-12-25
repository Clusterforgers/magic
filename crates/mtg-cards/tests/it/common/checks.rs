//! Goal: the checks of a corpus (a card directory and its Scryfall fixture directory) that stand for every count a table once held: files pair with records, fingerprints are current, the compiler's status follows its clauses, and the compiled sources load (this is not a test module itself).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use mtg_cards::card::{Card, ImplStatus, TokenFile};
use mtg_cards::load::{Library, Source, canonical, parse_json, slug};
use mtg_cards::support::{PrintedCard, has_rules_text, oracle_fingerprint};
use mtg_import::scryfall::{CardRecord, cards};
use serde_json::Value;

/// The command that rewrites the fingerprints of the card files and adds the reproduced cards to the ratchet list.
pub const UPDATE: &str = "MTG_UPDATE_CARDS=1 cargo test -p mtg-cards corpus::";

/// Where the steps for a new corpus card are written down.
pub const ADDING: &str = "docs/cards-dsl.md, \"Adding a corpus card\"";

/// A card directory and the Scryfall fixture directory it is checked against: the repository's own, or a copy a test changes.
pub struct Corpus {
    /// The directory of rules files (`cards/`), with `tokens/` inside.
    pub dir: PathBuf,
    /// The fixture: a directory of Scryfall objects, one `<slug of the card's name>.json` file per card.
    pub fixture: PathBuf,
}

/// The files with this extension directly in `dir`, in path order.
fn json_in(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("a readable directory")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    files
}

/// Every `.json` file below `dir`, in path order.
fn json_below(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)
        .expect("a readable directory")
        .flatten()
    {
        let path = entry.path();
        if path.is_dir() {
            found.extend(json_below(&path));
        } else if path.extension().is_some_and(|e| e == "json") {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// With `MTG_UPDATE_CARDS` set, rewrites every file of the repository's directory in canonical form with the
/// fingerprints of the fixture, once per run. Whoever loads the library first does it and the others wait, so the
/// run does not fail on a file it is about to mend.
pub fn update_repo_once() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if std::env::var_os("MTG_UPDATE_CARDS").is_none() {
            return;
        }
        for (path, text, wanted) in Corpus::repo().rewrites(true) {
            if text != wanted {
                std::fs::write(path, wanted).expect("a writable rules file");
            }
        }
    });
}

/// The compiled card as the file the loader would read.
pub fn source_of(card: &Card) -> Source {
    Source {
        path: format!("cards/{}.json", slug(&card.name)),
        text: canonical(card),
    }
}

impl Corpus {
    /// The corpus of this repository.
    pub fn repo() -> Corpus {
        Corpus {
            dir: super::cards_dir(),
            fixture: super::fixture_dir(),
        }
    }

    /// The card files (`cards/*.json`, the tokens aside), in path order.
    pub fn card_files(&self) -> Vec<PathBuf> {
        json_in(&self.dir)
    }

    /// The token files (`cards/tokens/*.json`), in path order.
    pub fn token_files(&self) -> Vec<PathBuf> {
        json_in(&self.dir.join("tokens"))
    }

    /// The predefined tokens as sources, named like the embedded files.
    pub fn token_sources(&self) -> Vec<Source> {
        self.token_files()
            .into_iter()
            .map(|path| Source {
                path: format!(
                    "cards/tokens/{}",
                    path.file_name().expect("a file name").to_string_lossy()
                ),
                text: std::fs::read_to_string(&path).expect("a token file"),
            })
            .collect()
    }

    /// The fixture files (`corpus/*.json`), in file-name order.
    pub fn fixture_files(&self) -> Vec<PathBuf> {
        json_in(&self.fixture)
    }

    /// The name and text of each fixture file, in file-name order.
    fn fixture_texts(&self) -> Vec<(String, String)> {
        self.fixture_files()
            .into_iter()
            .map(|path| {
                let file = path.file_name().expect("a file name");
                let text = std::fs::read_to_string(&path).expect("a fixture file");
                (file.to_string_lossy().into_owned(), text)
            })
            .collect()
    }

    /// The Scryfall objects of the fixture as stored, in file-name order.
    pub fn fixture_values(&self) -> Vec<Value> {
        self.fixture_texts()
            .into_iter()
            .map(|(file, text)| {
                serde_json::from_str(&text).unwrap_or_else(|e| panic!("{file}: {e}"))
            })
            .collect()
    }

    /// The imported record of each fixture file with the file's name, in file-name order. The repository's fixture
    /// does not change during a run, so its 11 000 files are read once per process and shared.
    pub fn records_with_files(&self) -> Vec<(String, CardRecord)> {
        if self.fixture == super::fixture_dir() {
            return self.repo_records().to_vec();
        }
        self.read_records()
    }

    /// The records of the repository's fixture, read once per process.
    fn repo_records(&self) -> &'static [(String, CardRecord)] {
        static REPO: OnceLock<Vec<(String, CardRecord)>> = OnceLock::new();
        REPO.get_or_init(|| self.read_records())
    }

    /// The imported record of each fixture file with the file's name, read from the files.
    fn read_records(&self) -> Vec<(String, CardRecord)> {
        self.fixture_texts()
            .into_iter()
            .map(|(file, text)| {
                // The importer reads a bulk array and isolates a bad entry; one object is an array of one.
                let mut found: Vec<_> = cards(format!("[{text}]").as_bytes()).collect();
                assert_eq!(found.len(), 1, "{file} holds one Scryfall object");
                let record = found
                    .remove(0)
                    .unwrap_or_else(|e| panic!("{file}: not a valid record: {e:?}"));
                (file, record)
            })
            .collect()
    }

    /// The imported records of the fixture, in file-name order.
    pub fn records(&self) -> Vec<CardRecord> {
        self.records_with_files()
            .into_iter()
            .map(|(_, record)| record)
            .collect()
    }

    /// Every fixture file that is not named after the slug of its card's name, or does not end in one newline.
    pub fn fixture_problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for ((file, record), (_, text)) in self
            .records_with_files()
            .into_iter()
            .zip(self.fixture_texts())
        {
            let wanted = format!("{}.json", slug(&record.name));
            if file != wanted {
                problems.push(format!(
                    "{}: tests/fixtures/corpus/{file} is not named after its card; rename it to \
                     {wanted} ({ADDING})",
                    record.name
                ));
            }
            if !text.ends_with('\n') || text.ends_with("\n\n") {
                problems.push(format!(
                    "{}: tests/fixtures/corpus/{file} does not end in exactly one newline ({ADDING})",
                    record.name
                ));
            }
        }
        problems
    }

    /// The imported cards of the fixture.
    pub fn printed(&self) -> Vec<PrintedCard> {
        if self.fixture == super::fixture_dir() {
            return Corpus::repo_printed().to_vec();
        }
        self.records().iter().map(super::printed_of).collect()
    }

    /// The imported cards of the repository's fixture, read once per process.
    pub fn repo_printed() -> &'static [PrintedCard] {
        static REPO: OnceLock<Vec<PrintedCard>> = OnceLock::new();
        REPO.get_or_init(|| {
            (Corpus::repo().repo_records().iter())
                .map(|(_, record)| super::printed_of(record))
                .collect()
        })
    }

    /// Every file of the directory (the tokens too) with its text and the canonical text it should have; with
    /// `fingerprints`, a `Full` or `Partial` card also carries the fingerprints of the fixture's text.
    fn rewrites(&self, fingerprints: bool) -> Vec<(PathBuf, String, String)> {
        let printed = self.printed();
        let mut rewrites = Vec::new();
        for path in json_below(&self.dir) {
            let name = path.file_name().expect("a file name").to_string_lossy();
            let text = std::fs::read_to_string(&path).expect("a rules file");
            let wanted = if path.parent().is_some_and(|dir| dir.ends_with("tokens")) {
                let token: TokenFile =
                    parse_json(&name, &text).unwrap_or_else(|e| panic!("{name}: {e:?}"));
                canonical(&token)
            } else {
                let mut card: Card =
                    parse_json(&name, &text).unwrap_or_else(|e| panic!("{name}: {e:?}"));
                let shown = printed.iter().find(|p| p.oracle_id == card.oracle_id);
                if let Some(shown) = shown.filter(|_| {
                    fingerprints
                        && matches!(card.impl_status, ImplStatus::Full | ImplStatus::Partial)
                }) {
                    for (face, shown) in card.faces.iter_mut().zip(&shown.faces) {
                        face.oracle_fingerprint = oracle_fingerprint(&shown.oracle_text);
                    }
                }
                canonical(&card)
            };
            rewrites.push((path, text, wanted));
        }
        rewrites
    }

    /// The files that are not in canonical form.
    pub fn non_canonical(&self) -> Vec<String> {
        self.rewrites(false)
            .into_iter()
            .filter(|(_, text, wanted)| text != wanted)
            .map(|(path, ..)| {
                path.file_name()
                    .expect("a file name")
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    /// The library of the directory, validated; a file the loader refuses stops the test with the commands that mend it.
    pub fn library(&self) -> Library {
        if self.dir == super::cards_dir() {
            return Corpus::repo_library().clone();
        }
        self.load()
    }

    fn load(&self) -> Library {
        Library::load_dir(&self.dir).unwrap_or_else(|errors| {
            panic!("{errors}\n(a missing or stale fingerprint: run `{UPDATE}`; see {ADDING})")
        })
    }

    /// The library of the repository's directory: its files change only in [`update_repo_once`], so one load serves the
    /// run.
    pub fn repo_library() -> &'static Library {
        static REPO: OnceLock<Library> = OnceLock::new();
        update_repo_once();
        REPO.get_or_init(|| Corpus::repo().load())
    }

    /// Every card file without exactly one fixture record, and every fixture record without exactly one card file.
    pub fn pairing_problems(&self) -> Vec<String> {
        let mut files: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for path in self.card_files() {
            let file = path.file_name().expect("a file name").to_string_lossy();
            let text = std::fs::read_to_string(&path).expect("a card file");
            let card: Card = parse_json(&file, &text).unwrap_or_else(|e| panic!("{file}: {e:?}"));
            files
                .entry(card.oracle_id)
                .or_default()
                .push((card.name, file.into_owned()));
        }
        let mut records: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for (file, record) in self.records_with_files() {
            records
                .entry(record.oracle_id.to_string())
                .or_default()
                .push((record.name, file));
        }
        let mut problems = Vec::new();
        for (id, named) in &files {
            if named.len() > 1 {
                problems.push(format!("{named:?} share the oracle id {id}"));
            }
            if !records.contains_key(id) {
                for (name, file) in named {
                    problems.push(format!(
                        "{name} (cards/{file}): no file of tests/fixtures/corpus/ has its oracle id; \
                         add its Scryfall object as tests/fixtures/corpus/{}.json ({ADDING})",
                        slug(name)
                    ));
                }
            }
        }
        for (id, named) in &records {
            if named.len() > 1 {
                problems.push(format!(
                    "the fixture holds {named:?} with one oracle id ({id}); one file for each card"
                ));
            }
            if !files.contains_key(id) {
                for (name, file) in named {
                    problems.push(format!(
                        "{name} (tests/fixtures/corpus/{file}): cards/ has no file with its oracle \
                         id; add cards/{}.json, then run `{UPDATE}` ({ADDING})",
                        slug(name)
                    ));
                }
            }
        }
        problems
    }

    /// Every `Full` or `Partial` face whose fingerprint is not that of the imported text, with the card.
    pub fn fingerprint_problems(&self) -> Vec<String> {
        if self.dir == super::cards_dir() {
            update_repo_once();
        }
        let printed = self.printed();
        let mut problems = Vec::new();
        // The files are read as data: the loader refuses a missing fingerprint without saying which command writes it.
        for path in self.card_files() {
            let file = path.file_name().expect("a file name").to_string_lossy();
            let text = std::fs::read_to_string(&path).expect("a card file");
            let card: Card = parse_json(&file, &text).unwrap_or_else(|e| panic!("{file}: {e:?}"));
            if !matches!(card.impl_status, ImplStatus::Full | ImplStatus::Partial) {
                continue;
            }
            let Some(shown) = printed.iter().find(|p| p.oracle_id == card.oracle_id) else {
                continue;
            };
            if shown.faces.len() != card.faces.len() {
                problems.push(format!(
                    "{}: the file has {} faces and the fixture {}",
                    card.name,
                    card.faces.len(),
                    shown.faces.len()
                ));
                continue;
            }
            for (index, (face, shown)) in card.faces.iter().zip(&shown.faces).enumerate() {
                let wanted = oracle_fingerprint(&shown.oracle_text);
                let state = match face.oracle_fingerprint.as_str() {
                    "" => "missing",
                    held if held != wanted => "stale",
                    _ => continue,
                };
                problems.push(format!(
                    "{}: the fingerprint of face {index} is {state}; run `{UPDATE}` ({ADDING})",
                    card.name
                ));
            }
        }
        problems
    }

    /// Every compiled card whose status is not the one its clauses earn: `Manual` when none is read, `Full` when all are,
    /// `Partial` between; and every card that compiles to nothing though it has rules text, or the reverse.
    pub fn status_problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for shown in self.printed() {
            let compiled = super::compiled(&shown);
            let has_text = shown
                .faces
                .iter()
                .any(|face| has_rules_text(&face.oracle_text));
            let Some(card) = &compiled.card else {
                if has_text {
                    problems.push(format!("{}: rules text but no compiled card", shown.name));
                }
                continue;
            };
            if !has_text {
                problems.push(format!(
                    "{}: a compiled card without rules text",
                    shown.name
                ));
            }
            let total = compiled.clauses.len();
            let read = compiled.clauses.iter().filter(|clause| clause.read).count();
            let wanted = if read == 0 {
                ImplStatus::Manual
            } else if read == total {
                ImplStatus::Full
            } else {
                ImplStatus::Partial
            };
            if card.impl_status != wanted {
                problems.push(format!(
                    "{}: {:?} with {read} of {total} clauses read, wanted {wanted:?}",
                    shown.name, card.impl_status
                ));
            }
        }
        problems
    }

    /// The compiled cards, with the tokens, as sources that do not load, or whose cards differ from the imported text;
    /// one source for each card that has rules text.
    pub fn compiled_problems(&self) -> Vec<String> {
        let printed = self.printed();
        let mut sources: Vec<Source> = printed
            .iter()
            .filter_map(|shown| super::compiled(shown).card)
            .map(|card| source_of(&card))
            .collect();
        let with_text = printed
            .iter()
            .filter(|shown| {
                shown
                    .faces
                    .iter()
                    .any(|face| has_rules_text(&face.oracle_text))
            })
            .count();
        let mut problems = Vec::new();
        if sources.len() != with_text {
            problems.push(format!(
                "{} compiled sources for {with_text} cards with rules text",
                sources.len()
            ));
        }
        sources.extend(self.token_sources());
        match Library::from_sources(&sources) {
            Ok(library) => problems.extend(
                library
                    .check_printed_naming(&printed, &super::draft_names())
                    .iter()
                    .map(ToString::to_string),
            ),
            Err(errors) => problems.push(errors.to_string()),
        }
        problems
    }
}
