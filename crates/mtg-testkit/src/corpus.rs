//! Real card data for engine tests: the cards of the `mtg-cards` corpus, by name.
//!
//! Each card is the imported Scryfall record of its file in `crates/mtg-cards/tests/fixtures/corpus/`
//! put through the assembly the server uses, with the rules files of this repository and the
//! capabilities of this engine, so a test plays what a game would be given. [`Corpus::new`] takes
//! other capabilities, to see what a card becomes once the engine runs more.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use mtg_cards::assemble::Assembled;
use mtg_cards::card::Card;
use mtg_cards::draft::{DraftRules, ReadState};
use mtg_cards::proposal::partial::PartialProof;
use mtg_cards::support::{SupportRecord, read_hash};
use mtg_cards::{Caps, CardDefinition, PrintedCard, PrintedFace, builtin};
use mtg_core::color::ColorSet;
use mtg_core::mana::ManaType;
use mtg_import::scryfall::{CardRecord, cards};
use thiserror::Error;

/// The directory of Scryfall objects (trimmed) of the corpus: one `<slug of the card's name>.json` file per card.
pub fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cards/tests/fixtures/corpus")
}

/// The files of [`fixture_dir`], in file-name order, as the one JSON array of Scryfall objects that the importer streams.
/// The fixture does not change during a run, so its files are read once per process and each caller gets a copy.
pub fn scryfall_array() -> Result<String, CorpusError> {
    static ARRAY: OnceLock<String> = OnceLock::new();
    if let Some(array) = ARRAY.get() {
        return Ok(array.clone());
    }
    let array = read_scryfall_array()?;
    Ok(ARRAY.get_or_init(|| array).clone())
}

/// The files of [`fixture_dir`] as one JSON array, read from the disk.
fn read_scryfall_array() -> Result<String, CorpusError> {
    let dir = fixture_dir();
    let unreadable =
        |error: std::io::Error| CorpusError::Data(format!("{}: {error}", dir.display()));
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(unreadable)? {
        let path = entry.map_err(unreadable)?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            files.push(path);
        }
    }
    files.sort();
    let mut array = String::from("[");
    for (at, file) in files.iter().enumerate() {
        if at > 0 {
            array.push(',');
        }
        let text = std::fs::read_to_string(file).map_err(unreadable)?;
        array.push_str(text.trim());
    }
    array.push(']');
    Ok(array)
}

/// Why a corpus card could not be had.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CorpusError {
    /// The corpus has no card of that name.
    #[error("the corpus has no card named {0:?}")]
    UnknownCard(String),
    /// The data the corpus is made from does not load.
    #[error("the corpus data does not load: {0}")]
    Data(String),
}

/// The cards of the corpus, assembled for one set of capabilities.
#[derive(Debug)]
pub struct Corpus {
    cards: Vec<Entry>,
    by_name: BTreeMap<String, usize>,
    /// The cards by the name of one of their faces, asked only when no card has that full name.
    by_face: BTreeMap<String, usize>,
}

#[derive(Debug)]
struct Entry {
    assembled: Assembled,
    definition: Arc<CardDefinition>,
    name: String,
}

/// An imported record as the strings assembly reads: what the server makes of a stored card row, here from the record itself.
pub fn printed_card(record: &CardRecord) -> PrintedCard {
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

impl Corpus {
    /// Assembles the corpus for an engine with these capabilities.
    pub fn new(caps: &Caps) -> Result<Corpus, CorpusError> {
        let rules = builtin::library().map_err(|errors| CorpusError::Data(errors.to_string()))?;
        let mut corpus = Corpus {
            cards: Vec::new(),
            by_name: BTreeMap::new(),
            by_face: BTreeMap::new(),
        };
        // The color identity of the pieces of each meld pair, by the name of the card they meld into.
        let mut melded: BTreeMap<String, ColorSet> = BTreeMap::new();
        for record in cards(scryfall_array()?.as_bytes()) {
            let record = record.map_err(|error| CorpusError::Data(error.to_string()))?;
            let assembled = rules.assemble(&printed_card(&record), caps);
            if let Some(result) = &record.melds_into {
                let pieces = melded.entry(result.clone()).or_insert(ColorSet::EMPTY);
                *pieces = assembled
                    .definition
                    .color_identity()
                    .iter()
                    .fold(*pieces, ColorSet::with);
            }
            let at = corpus.cards.len();
            corpus
                .by_name
                .entry(record.name.to_lowercase())
                .or_insert(at);
            for face in record.faces() {
                corpus.by_face.entry(face.name.to_lowercase()).or_insert(at);
            }
            corpus.cards.push(Entry {
                definition: Arc::new(assembled.definition.clone()),
                assembled,
                name: record.name,
            });
        }
        // A meld result is in the identity of the cards it melds from (CR 903.4), as Scryfall gives it.
        for entry in &mut corpus.cards {
            if let Some(pieces) = melded.get(&entry.name) {
                let definition = entry
                    .assembled
                    .definition
                    .clone()
                    .with_meld_identity(*pieces);
                entry.definition = Arc::new(definition.clone());
                entry.assembled.definition = definition;
            }
        }
        Ok(corpus)
    }

    fn entry(&self, name: &str) -> Result<&Entry, CorpusError> {
        let key = name.to_lowercase();
        self.by_name
            .get(&key)
            .or_else(|| self.by_face.get(&key))
            .and_then(|&at| self.cards.get(at))
            .ok_or_else(|| CorpusError::UnknownCard(name.to_owned()))
    }

    /// The card called `name` (its full name or the name of one face, in any case), as the engine plays it.
    pub fn card(&self, name: &str) -> Result<Arc<CardDefinition>, CorpusError> {
        self.entry(name).map(|entry| Arc::clone(&entry.definition))
    }

    /// How well these capabilities play the card.
    pub fn support(&self, name: &str) -> Result<&SupportRecord, CorpusError> {
        self.entry(name).map(|entry| &entry.assembled.support)
    }

    /// The full names of all the cards, in file-name order of the fixture.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.cards.iter().map(|entry| entry.name.as_str())
    }
}

/// The corpus for the capabilities of this engine, assembled once.
pub fn corpus() -> Result<&'static Corpus, CorpusError> {
    static CORPUS: OnceLock<Result<Corpus, CorpusError>> = OnceLock::new();
    CORPUS
        .get_or_init(|| Corpus::new(&mtg_engine::caps()))
        .as_ref()
        .map_err(Clone::clone)
}

/// The corpus card called `name`, as this engine plays it.
pub fn card(name: &str) -> Result<Arc<CardDefinition>, CorpusError> {
    corpus()?.card(name)
}

/// The directory of the drafts, the whole rules of cards outside the corpus that no player has read yet.
fn drafts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts")
}

/// The card with this full name as a game plays it: the corpus card when all its rules are there, else its draft, held to
/// the checks a server holds a draft to, and a corpus card in part when there is no draft. Each draft is made once per
/// process.
pub fn played_card(name: &str) -> Result<Arc<CardDefinition>, CorpusError> {
    static MADE: OnceLock<Mutex<BTreeMap<String, Arc<CardDefinition>>>> = OnceLock::new();
    let printed = card(name);
    if let Ok(card) = &printed
        && card.manual.is_empty()
    {
        return Ok(Arc::clone(card));
    }
    let made = MADE.get_or_init(Mutex::default);
    let known = made.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(card) = known.get(name) {
        return Ok(Arc::clone(card));
    }
    drop(known);
    let card = match (drafted(name), printed) {
        (Ok(card), _) => Arc::new(card),
        (Err(CorpusError::UnknownCard(_)), Ok(card)) => return Ok(card),
        (Err(problem), _) => return Err(problem),
    };
    made.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name.to_owned(), Arc::clone(&card));
    Ok(card)
}

/// What the notes beside the draft in `file` say: whether a clause reads in other words than the card, and the proof of a
/// partial draft, which only a trusted Forge translation carries.
fn notes(file: &str) -> Result<(bool, Option<PartialProof>), serde_json::Error> {
    let meta = std::fs::read_to_string(drafts_dir().join("meta").join(file)).unwrap_or_default();
    let mut meta: serde_json::Value = serde_json::from_str(&meta).unwrap_or_default();
    let trusted = meta["source"] == "forge" && meta["oracle_matches"] == true;
    let proof = Some(meta["proof"].take()).filter(|proof| trusted && !proof.is_null());
    let proof = proof.map(serde_json::from_value).transpose()?;
    Ok((meta["differs"] == true, proof))
}

/// The card its draft and the record beside it make.
fn drafted(name: &str) -> Result<CardDefinition, CorpusError> {
    let data = |problem: String| CorpusError::Data(format!("the draft of {name}: {problem}"));
    let file = format!("{}.json", mtg_cards::load::slug(name));
    let rules = std::fs::read_to_string(drafts_dir().join(&file))
        .map_err(|_| CorpusError::UnknownCard(name.to_owned()))?;
    let record = std::fs::read_to_string(drafts_dir().join("fixtures").join(&file))
        .map_err(|error| data(error.to_string()))?;
    let record = cards(format!("[{record}]").as_bytes())
        .next()
        .ok_or_else(|| data("no record".to_owned()))?
        .map_err(|error| data(error.to_string()))?;
    let printed = printed_card(&record);
    let rules: Card = serde_json::from_str(&rules).map_err(|error| data(error.to_string()))?;
    let (differs, proof) = notes(&file).map_err(|error| data(error.to_string()))?;
    let row = DraftRules {
        oracle_id: printed.oracle_id.clone(),
        read_hash: read_hash(&printed, &rules),
        rules: serde_json::to_value(&rules).map_err(|error| data(error.to_string()))?,
        read: ReadState::Pending,
        forge: proof.is_some(),
        proof,
        differs,
    };
    let library = builtin::library().map_err(|errors| CorpusError::Data(errors.to_string()))?;
    let (library, left_out) = library.with_drafts(&[row]);
    match left_out.first() {
        Some(problem) => Err(data(problem.message.clone())),
        None => Ok(library.assemble(&printed, &mtg_engine::caps()).definition),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a card the corpus lacks plays its draft, whole or with the clauses its proof leaves by hand, and a name neither holds is refused; the fixture directory loads as one array in file-name order (read once and shared), the corpus holds every card of the rules directory and of the fixture once, finds them by full name or face name in any case, and refuses a name it does not have.
    use super::*;
    use mtg_core::color::Color;
    use rstest::rstest;

    #[test]
    fn the_fixture_directory_loads_as_one_array_in_file_name_order() {
        let files = std::fs::read_dir(fixture_dir()).unwrap().count();
        let records: Vec<serde_json::Value> =
            serde_json::from_str(&scryfall_array().unwrap()).unwrap();
        assert_eq!(records.len(), files, "one object in each file");
        let files: Vec<String> = records
            .iter()
            .map(|record| {
                format!(
                    "{}.json",
                    mtg_cards::load::slug(record["name"].as_str().unwrap())
                )
            })
            .collect();
        assert!(
            files.windows(2).all(|pair| pair[0] < pair[1]),
            "the array follows the file names: {files:?}"
        );
    }

    /// Every hundredth draft stands in for the whole ones, beside every partial one; `drafts::` of `mtg-cli` holds each to
    /// the checker.
    #[test]
    fn a_card_the_corpus_lacks_plays_its_draft() {
        let mut files: Vec<PathBuf> = std::fs::read_dir(drafts_dir().join("fixtures"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        files.sort();
        let partial = |file: &PathBuf| {
            let rules = drafts_dir().join(file.file_name().unwrap());
            let rules: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(rules).unwrap()).unwrap();
            rules["impl_status"] == "Partial"
        };
        let mut in_part = 0;
        for (at, file) in files.iter().enumerate() {
            let by_hand = partial(file);
            in_part += usize::from(by_hand);
            if at % 100 != 0 && !by_hand {
                continue;
            }
            let record: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
            let name = record["name"].as_str().unwrap();
            let whole = card(name).is_ok_and(|card| card.manual.is_empty());
            assert!(
                !whole,
                "{name} has a draft beside all its rules in the corpus"
            );
            let played = played_card(name).unwrap();
            assert!(!played.rules.is_empty() || by_hand, "{name}");
            assert_eq!(played.manual.is_empty(), !by_hand, "{name}");
            assert!(played.read || by_hand, "{name}");
            assert!(Arc::ptr_eq(&played, &played_card(name).unwrap()), "{name}");
        }
        assert!(
            in_part > 0,
            "no partial draft is left: the proof goes unread"
        );
        assert_eq!(
            played_card("No Such Card"),
            Err(CorpusError::UnknownCard("No Such Card".to_owned()))
        );
        assert!(Arc::ptr_eq(
            &played_card("Grizzly Bears").unwrap(),
            &card("Grizzly Bears").unwrap()
        ));
    }

    #[test]
    fn the_shared_array_is_the_array_on_the_disk() {
        let shared = scryfall_array().unwrap();
        assert_eq!(shared, read_scryfall_array().unwrap());
        assert_eq!(scryfall_array().unwrap(), shared);
    }

    #[test]
    fn every_card_file_and_fixture_record_is_there_once() {
        let corpus = corpus().unwrap();
        let names: Vec<&str> = corpus.names().collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len(), "a name twice");
        let files = builtin::library().unwrap().cards().count();
        assert_eq!(names.len(), files, "one entry for each card file");
        assert_eq!(
            names.len(),
            cards(scryfall_array().unwrap().as_bytes()).count()
        );
        for name in &names {
            assert!(
                builtin::library().unwrap().card_by_name(name).is_some(),
                "{name}"
            );
        }
    }

    #[rstest]
    #[case::full_name("Lightning Bolt", "Lightning Bolt")]
    #[case::any_case("lIgHtNiNg bOlT", "Lightning Bolt")]
    #[case::front_face("Fire", "Fire // Ice")]
    #[case::back_face_of_a_split_card("Ice", "Fire // Ice")]
    #[case::whole_name_of_a_split_card("Fire // Ice", "Fire // Ice")]
    #[case::adventure("Stomp", "Bonecrusher Giant")]
    #[case::a_full_name_before_a_face_of_another_card("Reanimate", "Reanimate")]
    #[case::punctuation("Gaea's Cradle", "Gaea's Cradle")]
    fn a_card_is_found_by_any_of_its_names(#[case] asked: &str, #[case] front: &str) {
        assert_eq!(card(asked).unwrap().name, front);
    }

    #[rstest]
    #[case::brisela("Brisela, Voice of Nightmares", Color::White)]
    #[case::chittering_host("Chittering Host", Color::Black)]
    #[case::hanweir("Hanweir, the Writhing Township", Color::Red)]
    #[case::a_piece_keeps_its_own("Bruna, the Fading Light", Color::White)]
    #[case::a_piece_of_the_hanweir_pair("Hanweir Battlements", Color::Red)]
    fn a_meld_result_has_the_color_identity_of_the_cards_it_melds_from(
        #[case] name: &str,
        #[case] identity: Color,
    ) {
        let found = card(name).unwrap();
        assert_eq!(
            found.color_identity(),
            ColorSet::EMPTY.with(identity),
            "{name}"
        );
    }

    #[test]
    fn a_name_the_corpus_lacks_is_refused() {
        assert_eq!(
            card("Black Lotus").unwrap_err(),
            CorpusError::UnknownCard("Black Lotus".into())
        );
    }

    #[rstest]
    #[case::an_engine_that_runs_nothing(Caps::none(), mtg_cards::support::Support::Manual, 0)]
    #[case::this_engine(mtg_engine::caps(), mtg_cards::support::Support::Verified, 1)]
    fn other_capabilities_change_what_a_card_becomes(
        #[case] caps: Caps,
        #[case] state: mtg_cards::support::Support,
        #[case] abilities: usize,
    ) {
        let corpus = Corpus::new(&caps).unwrap();
        assert_eq!(corpus.support("Llanowar Elves").unwrap().support, state);
        assert_eq!(
            corpus.card("Llanowar Elves").unwrap().abilities.len(),
            abilities
        );
        assert_eq!(
            corpus.card("Forest").unwrap().abilities.len(),
            1,
            "the land type needs no rules"
        );
    }

    #[test]
    fn the_same_card_is_shared_not_copied() {
        let (first, second) = (card("Forest").unwrap(), card("forest").unwrap());
        assert!(Arc::ptr_eq(&first, &second));
    }
}
