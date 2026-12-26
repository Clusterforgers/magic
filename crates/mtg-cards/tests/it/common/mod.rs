//! Goal: shared helpers for the integration tests: the corpus directory, the directory of imported Scryfall fixtures and the checks of the corpus that derive every count from them (this is not a test module itself).
#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, OnceLock};

use mtg_cards::compile::{Compiled, compile};
use mtg_cards::load::Source;
use mtg_cards::support::{PrintedCard, PrintedFace};
use mtg_core::mana::ManaType;
use mtg_import::scryfall::CardRecord;

pub mod checks;
pub mod kept;

pub use checks::{ADDING, Corpus, UPDATE, update_repo_once};
use kept::Known;

/// The directory of Scryfall objects (Oracle Cards records), one `<slug>.json` file per card of the corpus.
pub fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/corpus")
}

/// The directory of rules files.
pub fn cards_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("cards")
}

/// The predefined tokens (`cards/tokens/`, whichever files are there) that a compiled card may name.
pub fn token_sources() -> Vec<Source> {
    Corpus::repo().token_sources()
}

/// An imported record as the strings validation compares with.
pub fn printed_of(record: &CardRecord) -> PrintedCard {
    PrintedCard {
        layout: record.layout.keyword().to_owned(),
        oracle_id: record.oracle_id.to_string(),
        name: record.name.clone(),
        keywords: record.keywords.clone(),
        faces: record
            .faces()
            .map(|face| PrintedFace {
                name: face.name.clone(),
                mana_cost: face.mana_cost.clone(),
                type_line: face.type_line.clone(),
                oracle_text: face.oracle_text.clone(),
                power: face.power.clone(),
                toughness: face.toughness.clone(),
                loyalty: face.loyalty.clone(),
                defense: face.defense.clone(),
                colors: face
                    .colors
                    .iter()
                    .map(|color| ManaType::from(color).symbol().to_string())
                    .collect(),
            })
            .collect(),
    }
}

/// The imported records of the corpus, as the importer reads them.
pub fn records() -> Vec<CardRecord> {
    Corpus::repo().records()
}

/// The imported cards of the corpus.
pub fn printed() -> Vec<PrintedCard> {
    Corpus::repo().printed()
}

/// The newest `oracle-cards-*.jsonl.gz` of `MTG_REAL_DATA_DIR`, else of `MTG_CACHE_DIR`, else of the `mtg-cli` cache;
/// `None` when there is none (CI, a machine that never fetched).
pub fn find_oracle_cards() -> Option<PathBuf> {
    let root = std::env::var_os("MTG_REAL_DATA_DIR")
        .or_else(|| std::env::var_os("MTG_CACHE_DIR"))
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("XDG_CACHE_HOME").map(|dir| PathBuf::from(dir).join("mtg-cli"))
        })
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache/mtg-cli"))
        })?;
    let is_oracle_cards = |path: &PathBuf| {
        path.file_name().is_some_and(|name| {
            let name = name.to_string_lossy();
            name.starts_with("oracle-cards-") && name.ends_with(".jsonl.gz")
        })
    };
    let mut files: Vec<PathBuf> = [root.join("scryfall"), root]
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(is_oracle_cards)
        .collect();
    files.sort_by_key(|path| path.file_name().map(ToOwned::to_owned));
    files.pop()
}

/// The day an Oracle Cards download was taken, from its name (`oracle-cards-20261125100201.jsonl.gz` is `2026-11-25`);
/// `None` for another name.
pub fn download_day(file: &Path) -> Option<String> {
    let name = file.file_name()?.to_str()?;
    let stamp = name.strip_prefix("oracle-cards-")?.get(..8)?;
    stamp
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| format!("{}-{}-{}", &stamp[..4], &stamp[4..6], &stamp[6..8]))
}

/// The oracle ids of the fixture records released after the download was taken: cards a later refresh fetched, which
/// the download cannot hold, so a check against it passes them over.
pub fn newer_than_download(file: &Path) -> BTreeSet<String> {
    let Some(day) = download_day(file) else {
        return BTreeSet::new();
    };
    Corpus::repo()
        .fixture_values()
        .iter()
        .filter(|record| {
            record["released_at"]
                .as_str()
                .is_some_and(|released| released > day.as_str())
        })
        .filter_map(|record| record["oracle_id"].as_str().map(ToOwned::to_owned))
        .collect()
}

/// Every card of an Oracle Cards download, as the importer reads it (a record it cannot read is left out).
pub fn printed_of_download(file: &Path) -> Vec<PrintedCard> {
    let reader = std::io::BufReader::new(std::fs::File::open(file).expect("a readable download"));
    mtg_import::scryfall::cards_jsonl(flate2::read::GzDecoder::new(reader))
        .filter_map(Result::ok)
        .map(|record| printed_of(&record))
        .collect()
}

/// The lowercase card and face names of the drafts (`crates/mtg-cli/drafts`): known cards a corpus rule may name.
pub fn draft_names() -> BTreeSet<String> {
    #[derive(serde::Deserialize)]
    struct Named {
        name: String,
        #[serde(default)]
        faces: Vec<Face>,
    }
    #[derive(serde::Deserialize)]
    struct Face {
        name: String,
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts");
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(&dir).expect("the drafts directory") {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            let card: Named = serde_json::from_str(&std::fs::read_to_string(&path).unwrap())
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            names.insert(card.name.to_lowercase());
            names.extend(card.faces.into_iter().map(|f| f.name.to_lowercase()));
        }
    }
    names
}

/// `f` over `items` on every core, in the order of `items`: for the corpus walks that would take minutes on one thread.
/// A panic in `f` is raised again in the caller.
pub fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(index) else {
                            break out;
                        };
                        out.push((index, f(item)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

/// What the compiler makes of `shown`: a card of the repository's corpus is compiled once per process, when a test first
/// asks for it, and shared, so the tests that walk the corpus pay one compile and a test of a part of it that part; a
/// card outside it, or changed from it, is compiled now.
pub fn compiled(shown: &PrintedCard) -> Compiled {
    type Shared = HashMap<&'static str, (&'static PrintedCard, OnceLock<Compiled>)>;
    static REPO: OnceLock<Shared> = OnceLock::new();
    let repo = REPO.get_or_init(|| {
        (Corpus::repo_printed().iter())
            .map(|card| (card.oracle_id.as_str(), (card, OnceLock::new())))
            .collect()
    });
    match repo.get(shown.oracle_id.as_str()) {
        Some((card, held)) if *card == shown => held.get_or_init(|| compile(card)).clone(),
        _ => compile(shown),
    }
}

/// How many tests a walk over every card of the corpus is cut into, so that the runner spreads it over the cores: a test
/// takes its part as `#[values(0, 1, ..)] part: usize`, and [`part`] fails when a part is left out of the values.
pub const PARTS: usize = 16;

/// The cards of the corpus in this part, every [`PARTS`]th.
pub fn part(part: usize) -> impl Iterator<Item = &'static PrintedCard> {
    assert!(part < PARTS);
    Corpus::repo_printed().iter().skip(part).step_by(PARTS)
}

/// The lowercase names of the corpus cards, which a rule may name.
pub fn repo_names() -> &'static BTreeSet<String> {
    static NAMES: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
        (Corpus::repo_printed().iter())
            .map(|card| card.name.to_lowercase())
            .collect()
    });
    &NAMES
}

/// [`repo_names`], found in the texts of a card.
pub fn repo_known() -> &'static Known<'static> {
    static KNOWN: LazyLock<Known<'static>> = LazyLock::new(|| Known::new(repo_names()));
    &KNOWN
}

/// The card as an input of a kept verdict.
pub fn json_of<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("data that serializes")
}
