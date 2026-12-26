//! Reading rules files: parsing with paths in errors, the library of cards and tokens, and the canonical text of a file.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::ability::Ability;
use crate::assemble::{Assembled, assemble_record};
use crate::card::{Card, ImplStatus, TokenFile};
use crate::cores::par_map;
use crate::draft::{Draft, DraftRules, ReadState};
use crate::pretty::pretty;
use crate::proposal::ClauseReport;
use crate::proposal::partial::{Mark, PartialProof};
use crate::read_backs::ReadBacks;
use crate::support::{
    Caps, PrintedCard, Support, SupportRecord, drifted_support, held_back, support,
};
use crate::validate::{Problem, check_card, check_printed, check_token};

mod decisions;

use decisions::Decisions;

/// A problem in a file: which file, where inside it, and what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError {
    /// The file, as the source named it (`cards/serra_angel.json`).
    pub file: String,
    /// The path inside the file; empty for the file as a whole.
    pub path: String,
    /// What is wrong.
    pub message: String,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            write!(f, "{}: {}", self.file, self.message)
        } else {
            write!(f, "{}: {}: {}", self.file, self.path, self.message)
        }
    }
}

impl std::error::Error for LoadError {}

/// Every problem found while loading a library, one per line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadErrors(pub Vec<LoadError>);

impl fmt::Display for LoadErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, error) in self.0.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "{error}")?;
        }
        Ok(())
    }
}

impl std::error::Error for LoadErrors {}

/// A file's name and text, however they were obtained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The name used in errors; a path with a `tokens` directory marks a token file.
    pub path: String,
    /// The JSON text.
    pub text: String,
}

impl Source {
    fn is_token(&self) -> bool {
        self.path
            .split('/')
            .rev()
            .skip(1)
            .any(|part| part == "tokens")
    }

    fn stem(&self) -> &str {
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        name.strip_suffix(".json").unwrap_or(name)
    }
}

/// The lowercase ASCII slug of a card name: letters and digits, words joined by `_`.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let mapped = match c {
            'Æ' | 'æ' => "ae".to_owned(),
            'á' | 'à' | 'â' | 'ä' | 'Á' | 'Â' => "a".to_owned(),
            'é' | 'è' | 'ê' | 'ë' | 'É' => "e".to_owned(),
            'í' | 'î' | 'ï' => "i".to_owned(),
            'ó' | 'ô' | 'ö' | 'Ö' => "o".to_owned(),
            'ú' | 'û' | 'ü' | 'Ú' | 'Û' => "u".to_owned(),
            '\'' | '\u{2019}' => String::new(),
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase().to_string(),
            _ => "_".to_owned(),
        };
        out.push_str(&mapped);
    }
    out.split('_')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

/// Parses a rules file; errors carry the path of the value that failed.
pub fn parse_json<T: DeserializeOwned>(file: &str, text: &str) -> Result<T, LoadError> {
    let mut deserializer = serde_json::Deserializer::from_str(text);
    serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        let path = error.path().to_string();
        let inner = error.into_inner();
        LoadError {
            file: file.to_owned(),
            path: if path == "." || path == "?" {
                String::new()
            } else {
                path
            },
            message: inner.to_string(),
        }
    })
}

/// Reads a value already parsed as JSON; errors carry the path of the value that failed.
fn parse_value<T: DeserializeOwned>(file: &str, value: &serde_json::Value) -> Result<T, LoadError> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        let path = error.path().to_string();
        LoadError {
            file: file.to_owned(),
            path: if path == "." || path == "?" {
                String::new()
            } else {
                path
            },
            message: error.into_inner().to_string(),
        }
    })
}

/// The rules the compiler generated for one card, as the database keeps them.
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedRules {
    /// The oracle id the rules are stored under.
    pub oracle_id: String,
    /// The rules as the JSON of a `Card`.
    pub rules: serde_json::Value,
}

/// The canonical text of a value: JSON in serde's field order, short values on one line, and a trailing newline.
pub fn canonical<T: Serialize>(value: &T) -> String {
    pretty(&serde_json::to_string(value).unwrap_or_default())
}

fn errors_of(file: &str, problems: Vec<Problem>) -> impl Iterator<Item = LoadError> + '_ {
    problems.into_iter().map(move |p| LoadError {
        file: file.to_owned(),
        path: p.path,
        message: p.message,
    })
}

/// All the rules files of a directory tree: cards by oracle id, predefined tokens by id.
#[derive(Debug, Clone, Default)]
pub struct Library {
    cards: BTreeMap<String, Card>,
    tokens: BTreeMap<String, TokenFile>,
    files: BTreeMap<String, String>,
    generated: BTreeSet<String>,
    drafts: BTreeMap<String, Draft>,
    /// What was decided of each card asked about; a clone, which is changed before it is used, starts empty.
    decisions: Decisions,
    /// What its rules and drafts read back as, shared with every clone and every library made of it.
    read_backs: Arc<ReadBacks>,
}

impl Library {
    /// The table of what rules read back as, shared by every library made of this one: what to fill it with and keep
    /// of it elsewhere.
    pub fn read_backs(&self) -> &ReadBacks {
        &self.read_backs
    }

    /// This library with the table of read-backs of `other`, for one built apart from it.
    #[must_use]
    pub fn sharing_read_backs(mut self, other: &Library) -> Library {
        self.read_backs = Arc::clone(&other.read_backs);
        self
    }

    /// Parses and validates the sources; every problem found is reported, not just the first.
    pub fn from_sources(sources: &[Source]) -> Result<Library, LoadErrors> {
        let mut library = Library::default();
        let mut errors = Vec::new();
        let mut cards = Vec::new();
        for source in sources {
            if source.is_token() {
                match parse_json::<TokenFile>(&source.path, &source.text) {
                    Ok(file) => {
                        if file.id != source.stem() {
                            errors.push(LoadError {
                                file: source.path.clone(),
                                path: "id".into(),
                                message: format!(
                                    "the file is named `{}.json`, so the id must be `{}`",
                                    source.stem(),
                                    source.stem()
                                ),
                            });
                        }
                        if library.tokens.insert(file.id.clone(), file).is_some() {
                            errors.push(LoadError {
                                file: source.path.clone(),
                                path: "id".into(),
                                message: "another token file has this id".into(),
                            });
                        }
                    }
                    Err(error) => errors.push(error),
                }
            } else {
                match parse_json::<Card>(&source.path, &source.text) {
                    Ok(card) => cards.push((source, card)),
                    Err(error) => errors.push(error),
                }
            }
        }
        let token_ids: BTreeSet<String> = library.tokens.keys().cloned().collect();
        for file in library.tokens.values() {
            let label = format!("tokens/{}.json", file.id);
            let path = sources
                .iter()
                .find(|s| s.is_token() && s.stem() == file.id)
                .map_or(label, |s| s.path.clone());
            errors.extend(errors_of(
                &path,
                check_token(&file.id, &file.token, &token_ids),
            ));
        }
        let mut names = BTreeSet::new();
        for (source, card) in cards {
            errors.extend(errors_of(&source.path, check_card(&card, &token_ids)));
            if source.stem() != slug(&card.name) {
                errors.push(LoadError {
                    file: source.path.clone(),
                    path: "name".into(),
                    message: format!(
                        "the file for `{}` is named `{}.json`",
                        card.name,
                        slug(&card.name)
                    ),
                });
            }
            if !names.insert(card.name.to_lowercase()) {
                errors.push(LoadError {
                    file: source.path.clone(),
                    path: "name".into(),
                    message: "another file has this name".into(),
                });
            }
            library
                .files
                .insert(card.oracle_id.clone(), source.path.clone());
            if library.cards.insert(card.oracle_id.clone(), card).is_some() {
                errors.push(LoadError {
                    file: source.path.clone(),
                    path: "oracle_id".into(),
                    message: "another file has this oracle id".into(),
                });
            }
        }
        if errors.is_empty() {
            Ok(library)
        } else {
            Err(LoadErrors(errors))
        }
    }

    /// Reads every `.json` file under `root` (any depth, sorted by path) and loads them.
    pub fn load_dir(root: &Path) -> Result<Library, LoadErrors> {
        let label = root
            .file_name()
            .map_or_else(|| "cards".to_owned(), |n| n.to_string_lossy().into_owned());
        let mut paths = Vec::new();
        let mut errors = Vec::new();
        collect(root, &mut paths, &mut errors, &label, root);
        paths.sort();
        let mut sources = Vec::new();
        for path in paths {
            let shown = format!(
                "{label}/{}",
                path.strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/")
            );
            match std::fs::read_to_string(&path) {
                Ok(text) => sources.push(Source { path: shown, text }),
                Err(error) => errors.push(LoadError {
                    file: shown,
                    path: String::new(),
                    message: error.to_string(),
                }),
            }
        }
        match Library::from_sources(&sources) {
            Ok(library) if errors.is_empty() => Ok(library),
            Ok(_) => Err(LoadErrors(errors)),
            Err(LoadErrors(mut more)) => {
                errors.append(&mut more);
                Err(LoadErrors(errors))
            }
        }
    }

    /// The rules of a card by oracle id.
    pub fn card(&self, oracle_id: &str) -> Option<&Card> {
        self.cards.get(oracle_id)
    }

    /// The rules of a card by its full name, else by one face name, ignoring case: "Reanimate" is Reanimate, not the
    /// back face of Grave Researcher.
    pub fn card_by_name(&self, name: &str) -> Option<&Card> {
        let wanted = name.to_lowercase();
        self.cards
            .values()
            .find(|card| card.name.to_lowercase() == wanted)
            .or_else(|| {
                self.cards.values().find(|card| {
                    card.faces
                        .iter()
                        .any(|face| face.name.to_lowercase() == wanted)
                })
            })
    }

    /// A predefined token by id.
    pub fn token(&self, id: &str) -> Option<&TokenFile> {
        self.tokens.get(id)
    }

    /// Every card, by oracle id.
    pub fn cards(&self) -> impl Iterator<Item = &Card> {
        self.cards.values()
    }

    /// Every predefined token, by id.
    pub fn tokens(&self) -> impl Iterator<Item = &TokenFile> {
        self.tokens.values()
    }

    /// The file a card was read from.
    pub fn file_of(&self, oracle_id: &str) -> Option<&str> {
        self.files.get(oracle_id).map(String::as_str)
    }

    /// Checks every card that has an imported counterpart against it; a card with none is a problem too.
    pub fn check_printed(&self, printed: &[PrintedCard]) -> Vec<LoadError> {
        self.check_printed_naming(printed, &BTreeSet::new())
    }

    /// `check_printed`, where a rule may also name one of `others`: the lowercase names of known cards without a
    /// file here (drafts, imported cards).
    pub fn check_printed_naming(
        &self,
        printed: &[PrintedCard],
        others: &BTreeSet<String>,
    ) -> Vec<LoadError> {
        let mut names = others.clone();
        names.extend(
            printed
                .iter()
                .flat_map(|p| std::iter::once(&p.name).chain(p.faces.iter().map(|f| &f.name)))
                .map(|n| n.to_lowercase()),
        );
        let token_ids: BTreeSet<String> = self.tokens.keys().cloned().collect();
        let by_id: BTreeMap<&str, &PrintedCard> =
            printed.iter().map(|p| (p.oracle_id.as_str(), p)).collect();
        let mut errors = Vec::new();
        for card in self.cards.values() {
            let file = self.files.get(&card.oracle_id).cloned().unwrap_or_default();
            match by_id.get(card.oracle_id.as_str()) {
                Some(shown) => errors.extend(errors_of(
                    &file,
                    check_printed(card, shown, &names, &token_ids),
                )),
                None => errors.push(LoadError {
                    file,
                    path: "oracle_id".into(),
                    message: "no imported card has this oracle id".into(),
                }),
            }
        }
        errors
    }

    /// The rules the compiler generated for a card, checked as a rules file is: structure, then the
    /// imported card (`names` are the cards a rule may name). The predefined tokens are this library's.
    pub fn check_generated(
        &self,
        card: &Card,
        printed: &PrintedCard,
        names: &BTreeSet<String>,
    ) -> Vec<LoadError> {
        let file = format!("cards/{}.json", slug(&card.name));
        let mut sources: Vec<Source> = self
            .tokens
            .values()
            .map(|token| Source {
                path: format!("cards/tokens/{}.json", token.id),
                text: canonical(token),
            })
            .collect();
        sources.push(Source {
            path: file.clone(),
            text: canonical(card),
        });
        match Library::from_sources(&sources) {
            Err(LoadErrors(errors)) => errors,
            Ok(library) => {
                let tokens: BTreeSet<String> = library.tokens.keys().cloned().collect();
                errors_of(&file, check_printed(card, printed, names, &tokens)).collect()
            }
        }
    }

    /// This library with generated rules added. A hand-written card wins over a generated one with
    /// the same oracle id; a row that does not parse or fails a check of the structure is left out
    /// and reported, so rules written by another build never stop the rest from loading.
    pub fn with_generated(&self, rows: &[GeneratedRules]) -> (Library, Vec<LoadError>) {
        let mut library = self.clone();
        let mut left_out = Vec::new();
        let tokens: BTreeSet<String> = self.tokens.keys().cloned().collect();
        for row in rows {
            if self.cards.contains_key(&row.oracle_id) {
                continue;
            }
            let file = format!("card_rules/{}", row.oracle_id);
            match load_row(&tokens, &file, &row.oracle_id, &row.rules) {
                Ok(card) => {
                    library.files.insert(card.oracle_id.clone(), file);
                    library.generated.insert(card.oracle_id.clone());
                    library.cards.insert(card.oracle_id.clone(), card);
                }
                Err(errors) => left_out.extend(errors),
            }
        }
        (library, left_out)
    }

    /// This library with the current draft of each card added, with the state of its read (Read tier). A later row
    /// for an oracle id replaces an earlier one. A row that does not parse, fails a check of the structure or is not
    /// whole (a status other than `full`, or a `Manual` ability) is left out and reported, unless it is a proved partial
    /// draft (`docs/cards-dsl.md`, Partial translations), which a compiled `Partial` row outranks unless the draft keeps strictly less by hand.
    pub fn with_drafts(&self, rows: &[DraftRules]) -> (Library, Vec<LoadError>) {
        let mut library = self.clone();
        let mut left_out = Vec::new();
        let tokens: BTreeSet<String> = self.tokens.keys().cloned().collect();
        // Admission reads the row and the rules files alone, so the rows share the cores.
        for (row, admitted) in rows
            .iter()
            .zip(par_map(rows, |row| self.admitted(&tokens, row)))
        {
            match admitted {
                Ok(Some(draft)) => {
                    library.drafts.insert(row.oracle_id.clone(), draft);
                }
                Ok(None) => {}
                Err(errors) => left_out.extend(errors),
            }
        }
        (library, left_out)
    }

    /// The problems of the rows `row` makes of `items` that [`Library::with_drafts`] would leave out, without building
    /// that library: each core makes a row, checks it and drops it, so a check of every draft holds one row a core and
    /// no copy of the library.
    pub fn drafts_left_out<T: Sync>(
        &self,
        items: &[T],
        row: impl Fn(&T) -> DraftRules + Sync,
    ) -> Vec<LoadError> {
        let tokens: BTreeSet<String> = self.tokens.keys().cloned().collect();
        par_map(items, |item| self.admitted(&tokens, &row(item)).err())
            .into_iter()
            .flatten()
            .flatten()
            .collect()
    }

    /// The draft `row` adds to this library: `None` when the card's own partial row keeps it out, the problems when the
    /// row is left out. Admission reads only the rules files and compiled rows, never the drafts added before.
    fn admitted(
        &self,
        tokens: &BTreeSet<String>,
        row: &DraftRules,
    ) -> Result<Option<Draft>, Vec<LoadError>> {
        let file = format!("card_drafts/{}", row.oracle_id);
        let card = load_row(tokens, &file, &row.oracle_id, &row.rules)?;
        let proof = match admission(self, row, &card) {
            Admission::Whole => None,
            Admission::Partial(proof) => Some(proof),
            Admission::Keeps => return Ok(None),
            Admission::Refused(message) => {
                return Err(vec![LoadError {
                    file,
                    path: "impl_status".into(),
                    message,
                }]);
            }
        };
        Ok(Some(Draft {
            card,
            read_hash: row.read_hash.clone(),
            read: row.read,
            forge: row.forge && !row.differs,
            proof,
            differs: row.differs,
        }))
    }

    /// The current draft of a card by oracle id, whatever its read state and whether or not a rules file or a compiled
    /// row outranks it: what the review and the deck check show.
    pub fn draft(&self, oracle_id: &str) -> Option<&Draft> {
        self.drafts.get(oracle_id)
    }

    /// Every current draft by oracle id, in id order.
    pub fn drafts(&self) -> impl Iterator<Item = (&str, &Draft)> {
        self.drafts.iter().map(|(id, draft)| (id.as_str(), draft))
    }

    /// Whether the rules a card has already decide it before its draft does: a `Verified` reading, or a rules file
    /// unless it is `Partial`, `Manual` or `Stale` and the draft is whole.
    fn outranks_draft(
        &self,
        id: &str,
        rules: Option<&Card>,
        record: &SupportRecord,
        draft: &Draft,
    ) -> bool {
        record.support == Support::Verified
            || (rules.is_some()
                && !self.generated.contains(id)
                && !(draft.proof.is_none() && record.support.yields_to_whole_draft()))
    }

    /// What the deck check shows of a card's draft: the read state that counts for `printed` (a verdict on another hash
    /// counts for nothing, so an edited draft or text is `pending` again) while the draft decides the card or would
    /// once read, that is while no rules file or `Verified` row outranks it and the engine runs it whole. `None`
    /// for a card without such a draft.
    pub fn draft_state(&self, printed: &PrintedCard, caps: &Caps) -> Option<ReadState> {
        self.decisions.get(
            printed,
            caps,
            |decided| decided.draft_known.then_some(decided.draft_state),
            || self.draft_state_now(printed, caps),
            |decided, state| {
                decided.draft_known = true;
                decided.draft_state = state;
            },
        )
    }

    /// The clauses a card's draft marked as differing reads back as other text, as its read sheet shows them; kept
    /// like every decision, since the deck list asks for every card of every deck.
    pub fn read_differs(
        &self,
        printed: &PrintedCard,
        caps: &Caps,
    ) -> Vec<crate::deck::ReadDiffers> {
        self.decisions.get(
            printed,
            caps,
            |decided| decided.differs.clone(),
            || self.differs_now(printed, caps),
            |decided, differs| decided.differs = Some(differs),
        )
    }

    /// What [`Library::read_differs`] answers, worked out again.
    fn differs_now(&self, printed: &PrintedCard, caps: &Caps) -> Vec<crate::deck::ReadDiffers> {
        self.draft(&printed.oracle_id)
            .filter(|draft| draft.differs)
            .map_or_default(|draft| {
                crate::deck::shown_differs(printed, self.draft_differs(draft, printed, caps))
            })
    }

    /// The clauses a card's current draft reads back as other text, whatever its mark; none for a card without one.
    pub fn draft_reads_back(&self, printed: &PrintedCard, caps: &Caps) -> Vec<ClauseReport> {
        self.draft(&printed.oracle_id)
            .map_or_default(|draft| self.draft_differs(draft, printed, caps))
    }

    /// Whether what a card's current draft reads back as is held, so that its state costs next to nothing to say; a
    /// card without a draft has nothing to read back.
    pub fn draft_is_read_back(&self, printed: &PrintedCard) -> bool {
        self.draft(&printed.oracle_id)
            .is_none_or(|draft| self.read_backs.holds(&draft.card, printed))
    }

    /// What [`Library::draft_state`] answers, worked out again.
    fn draft_state_now(&self, printed: &PrintedCard, caps: &Caps) -> Option<ReadState> {
        let id = printed.oracle_id.as_str();
        let rules = self.card(id);
        let draft = self.drafts.get(id)?;
        if self.outranks_draft(id, rules, &support(rules, printed, caps), draft) {
            return None;
        }
        draft.runs_by(printed, caps, || self.draft_differs(draft, printed, caps))?;
        Some(draft.state_for(printed))
    }

    /// The clauses of `printed` the card's draft reads back as other text ([`Draft::differs`]), kept like every
    /// decision: the support and the draft state of a card both ask, and a read back runs every writer of the draft.
    fn draft_differs(
        &self,
        draft: &Draft,
        printed: &PrintedCard,
        caps: &Caps,
    ) -> Vec<ClauseReport> {
        self.decisions.get(
            printed,
            caps,
            |decided| decided.draft_differs.clone(),
            || self.read_backs.differing(&draft.card, printed),
            |decided, differs| decided.draft_differs = Some(differs),
        )
    }

    /// The rules that decide an imported card and their support record, by the precedence of the Read tier: a rules
    /// file (one in state `Partial`, `Manual` or `Stale` only before a partial draft), then a `Verified` compiled row, then a draft in state `Read`, `Forge` or `Unverified`, then a compiled row
    /// of any other state, then nothing (a card with no rules text plays as printed).
    ///
    /// Rules that read back as other text than the card (a compiled row or a draft) play by hand with the reason
    /// `readback:Differs`; the hand-written corpus is held to the same read back by its tests. A whole rules file written
    /// for another text that no draft replaces plays as `Unverified` while the engine runs it (`drifted_support`), and so
    /// does a whole draft written for another text that no playing rules file replaces ([`Draft::drifted`]).
    fn decide(&self, printed: &PrintedCard, caps: &Caps) -> (Option<&Card>, SupportRecord, bool) {
        let (record, from_draft) = self.decisions.get(
            printed,
            caps,
            |decided| decided.record.clone(),
            || {
                let (_, record, from_draft) = self.decide_now(printed, caps);
                (record, from_draft)
            },
            |decided, made| decided.record = Some(made),
        );
        let id = printed.oracle_id.as_str();
        let rules = if from_draft {
            self.drafts.get(id).map(|draft| &draft.card)
        } else {
            self.card(id)
        };
        (rules, record, from_draft)
    }

    /// What [`Library::decide`] answers, worked out again.
    fn decide_now(
        &self,
        printed: &PrintedCard,
        caps: &Caps,
    ) -> (Option<&Card>, SupportRecord, bool) {
        let id = printed.oracle_id.as_str();
        let rules = self.card(id);
        let mut record = support(rules, printed, caps);
        if let Some(card) = rules
            && self.generated.contains(id)
            && matches!(record.support, Support::Verified | Support::Partial)
        {
            let differs = self.read_backs.differing(card, printed);
            if !differs.is_empty() {
                record = held_back(printed, Some(card), &differs);
            }
        }
        if let Some(draft) = self.drafts.get(id)
            && !self.outranks_draft(id, rules, &record, draft)
        {
            if let Some(read) =
                draft.record_by(printed, caps, || self.draft_differs(draft, printed, caps))
            {
                return (Some(&draft.card), read, true);
            }
            if !record.support.runs_whole()
                && record.support != Support::Partial
                && draft.state_for(printed) == ReadState::Approved
            {
                let differs = self.draft_differs(draft, printed, caps);
                if !differs.is_empty() {
                    record = held_back(printed, Some(&draft.card), &differs);
                }
            }
        }
        // A rules file outlives a change of the card's text: it plays on, unverified, until it is written for the new
        // text (live data moves before the corpus does).
        if record.support == Support::Stale
            && let Some(card) = rules
            && !self.generated.contains(id)
            && let Some(unverified) = drifted_support(card, printed, caps)
        {
            record = unverified;
        }
        // So does a whole draft, behind a rules file that plays.
        if let Some(draft) = self.drafts.get(id)
            && !self.outranks_draft(id, rules, &record, draft)
            && let Some(unverified) = draft.drifted(printed, caps)
        {
            return (Some(&draft.card), unverified, true);
        }
        (rules, record, false)
    }

    /// The support of an imported card by the precedence of the Read tier: a rules file, a `Verified` compiled row, a
    /// running draft (approved, trusted or pending), then any other compiled row; nothing if none of them is there.
    pub fn support(&self, printed: &PrintedCard, caps: &Caps) -> SupportRecord {
        self.decide(printed, caps).1
    }

    /// Whether the card's draft decides it (see [`Library::support`]).
    pub fn decided_by_draft(&self, printed: &PrintedCard, caps: &Caps) -> bool {
        self.decide(printed, caps).2
    }

    /// The definition of an imported card with the rules that decide it (see [`Library::support`]), if any.
    pub fn assemble(&self, printed: &PrintedCard, caps: &Caps) -> Assembled {
        self.decisions.get(
            printed,
            caps,
            |decided| decided.assembled.clone(),
            || {
                let (rules, record, from_draft) = self.decide(printed, caps);
                assemble_record(printed, rules, record, caps, from_draft)
            },
            |decided, assembled| decided.assembled = Some(assembled),
        )
    }

    /// Takes over what `previous` decided of the cards whose rules and draft are the same in both, so that a library
    /// built again for a changed compiled row, draft or verdict decides again only the cards that changed. `previous`
    /// must be built from the same rules files.
    pub fn inherit_decisions(&self, previous: &Library) {
        self.decisions.inherit(&previous.decisions, |id| {
            self.cards.get(id) == previous.cards.get(id)
                && self.generated.contains(id) == previous.generated.contains(id)
                && self.drafts.get(id) == previous.drafts.get(id)
        });
    }

    /// How many cards this library holds a decision on.
    pub fn decided(&self) -> usize {
        self.decisions.len()
    }
}

/// Parses and checks one stored row (a compiled card or a draft): its structure, and that it holds the card it is stored for.
fn load_row(
    tokens: &BTreeSet<String>,
    file: &str,
    oracle_id: &str,
    rules: &serde_json::Value,
) -> Result<Card, Vec<LoadError>> {
    let card = parse_value::<Card>(file, rules).map_err(|error| vec![error])?;
    let mut problems: Vec<LoadError> = errors_of(file, check_card(&card, tokens)).collect();
    if card.oracle_id != oracle_id {
        problems.push(LoadError {
            file: file.to_owned(),
            path: "oracle_id".into(),
            message: format!(
                "the row is for {oracle_id}, the rules for {}",
                card.oracle_id
            ),
        });
    }
    if problems.is_empty() {
        Ok(card)
    } else {
        Err(problems)
    }
}

/// Why a card cannot be a draft: a draft is a whole rules file, `full` with no `Manual` ability.
pub fn unwhole(card: &Card) -> Option<String> {
    if card.impl_status != ImplStatus::Full {
        return Some("a draft is a whole rules file: its status must be `full`".into());
    }
    card.abilities()
        .any(|(_, ability)| matches!(ability, Ability::Manual { .. }))
        .then(|| "a draft is a whole rules file: it has a `Manual` ability".into())
}

/// What `with_drafts` makes of a row.
enum Admission {
    /// A whole draft.
    Whole,
    /// A proved partial draft that plays.
    Partial(PartialProof),
    /// A proved partial draft that keeps less than the compiled row: the row keeps what it had.
    Keeps,
    /// Not admitted, and why.
    Refused(String),
}

/// The manual spans of a card as (face, start, end).
fn by_hand(card: &Card) -> BTreeSet<(usize, u32, u32)> {
    card.abilities()
        .filter_map(|(face, ability)| match ability {
            Ability::Manual { span, .. } => Some((face, span.start, span.end)),
            _ => None,
        })
        .collect()
}

/// Whether a draft is whole, or a partial draft that a proof backs and that keeps strictly less by hand than the
/// compiled `Partial` row of the card, if it has one (the no-loss rule).
fn admission(library: &Library, row: &DraftRules, card: &Card) -> Admission {
    let Some(message) = unwhole(card) else {
        return Admission::Whole;
    };
    let hand = by_hand(card);
    if hand.is_empty() || card.impl_status != ImplStatus::Partial {
        return Admission::Refused(message);
    }
    let Some(proof) = row.proof.clone().filter(|_| row.forge) else {
        return Admission::Refused(
            "a partial draft is a trusted Forge translation with a proof".into(),
        );
    };
    let proved: BTreeSet<(usize, u32, u32)> = proof
        .marks
        .iter()
        .filter(|mark| mark.mark == Mark::ByHand)
        .map(|mark| (mark.face, mark.span.start, mark.span.end))
        .collect();
    if proved != hand {
        return Admission::Refused(
            "the lines of a partial draft left by hand are not those its proof leaves".into(),
        );
    }
    let kept = library
        .cards
        .get(&row.oracle_id)
        .filter(|row| row.impl_status == ImplStatus::Partial)
        .map(by_hand);
    match kept {
        Some(before) if !(hand.is_subset(&before) && hand != before) => Admission::Keeps,
        _ => Admission::Partial(proof),
    }
}

fn collect(
    dir: &Path,
    found: &mut Vec<PathBuf>,
    errors: &mut Vec<LoadError>,
    label: &str,
    root: &Path,
) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            errors.push(LoadError {
                file: format!(
                    "{label}/{}",
                    dir.strip_prefix(root).unwrap_or(dir).to_string_lossy()
                ),
                path: String::new(),
                message: error.to_string(),
            });
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, found, errors, label, root);
        } else if path.extension().is_some_and(|e| e == "json") {
            found.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: loading collects every problem with its file and path, names files by slug, and keeps ids and names unique.
    use super::*;
    use rstest::rstest;

    const BOLT: &str = r#"{"oracle_id":"4457ed35-7c10-48c8-9776-456485fdf070","name":"Lightning Bolt","impl_status":"Manual","faces":[{"name":"Lightning Bolt"}]}"#;

    fn source(path: &str, text: &str) -> Source {
        Source {
            path: path.into(),
            text: text.into(),
        }
    }

    fn errors(sources: &[Source]) -> Vec<String> {
        Library::from_sources(sources)
            .err()
            .map_or_default(|e| e.0.iter().map(ToString::to_string).collect())
    }

    #[rstest]
    #[case("Lightning Bolt", "lightning_bolt")]
    #[case("Fire // Ice", "fire_ice")]
    #[case("Gaea's Cradle", "gaeas_cradle")]
    #[case("Jace, the Mind Sculptor", "jace_the_mind_sculptor")]
    #[case("Æther Vial", "aether_vial")]
    #[case("Lim-Dûl's Vault", "lim_duls_vault")]
    #[case(
        "Delver of Secrets // Insectile Aberration",
        "delver_of_secrets_insectile_aberration"
    )]
    fn slugs_are_lowercase_ascii(#[case] name: &str, #[case] expected: &str) {
        assert_eq!(slug(name), expected);
    }

    #[test]
    fn a_good_library_loads_and_finds_cards_three_ways() {
        let library = Library::from_sources(&[source("cards/lightning_bolt.json", BOLT)]).unwrap();
        assert_eq!(library.cards().count(), 1);
        assert!(
            library
                .card("4457ed35-7c10-48c8-9776-456485fdf070")
                .is_some()
        );
        assert!(library.card_by_name("LIGHTNING BOLT").is_some());
        assert_eq!(
            library.file_of("4457ed35-7c10-48c8-9776-456485fdf070"),
            Some("cards/lightning_bolt.json")
        );
    }

    #[rstest]
    #[case::syntax("{", "cards/x.json: EOF while parsing")]
    #[case::unknown_field(
        r#"{"oracle_id":"4457ed35-7c10-48c8-9776-456485fdf070","name":"X","impl_status":"Manual","faces":[],"id":1}"#,
        "cards/x.json: id: unknown field `id`"
    )]
    #[case::unknown_variant_with_path(
        r#"{"oracle_id":"4457ed35-7c10-48c8-9776-456485fdf070","name":"X","impl_status":"Full","faces":[{"name":"X","abilities":[{"Keyword":"Flyign"}]}]}"#,
        "cards/x.json: faces[0].abilities[0].Keyword: unknown variant `Flyign`"
    )]
    #[case::wrong_type(
        r#"{"oracle_id":"4457ed35-7c10-48c8-9776-456485fdf070","name":"X","impl_status":"Manual","faces":[{"name":"X","abilities":[{"Spell":{"effects":[{"Draw":{"count":"two"}}]}}]}]}"#,
        "faces[0].abilities[0].Spell.effects[0].Draw.count"
    )]
    fn parse_errors_name_the_file_and_the_path(#[case] text: &str, #[case] expected: &str) {
        let found = errors(&[source("cards/x.json", text)]);
        assert!(
            found.iter().any(|e| e.contains(expected)),
            "wanted {expected:?} in {found:#?}"
        );
    }

    #[test]
    fn every_file_is_reported_not_only_the_first() {
        let found = errors(&[source("cards/a.json", "{"), source("cards/b.json", "[")]);
        assert_eq!(found.len(), 2, "{found:#?}");
    }

    #[test]
    fn the_file_name_must_be_the_slug() {
        let found = errors(&[source("cards/bolt.json", BOLT)]);
        assert!(
            found
                .iter()
                .any(|e| e.contains("is named `lightning_bolt.json`")),
            "{found:#?}"
        );
    }

    #[test]
    fn duplicates_are_refused() {
        let other = BOLT.replace("Lightning Bolt", "Other Card");
        let found = errors(&[
            source("cards/lightning_bolt.json", BOLT),
            source("cards/lightning_bolt_again.json", BOLT),
            source("cards/other_card.json", &other),
        ]);
        assert!(
            found
                .iter()
                .any(|e| e.contains("another file has this oracle id")),
            "{found:#?}"
        );
        assert!(
            found
                .iter()
                .any(|e| e.contains("another file has this name")),
            "{found:#?}"
        );
    }

    #[test]
    fn tokens_are_found_by_directory_and_checked_by_name() {
        let treasure = r#"{"id":"treasure","token":{"name":"Treasure","types":["Artifact"],"subtypes":["Treasure"]}}"#;
        let library =
            Library::from_sources(&[source("cards/tokens/treasure.json", treasure)]).unwrap();
        assert!(library.token("treasure").is_some());
        let found = errors(&[source("cards/tokens/gold.json", treasure)]);
        assert!(
            found.iter().any(|e| e.contains("so the id must be `gold`")),
            "{found:#?}"
        );
    }

    #[test]
    fn a_named_token_must_exist() {
        let card = r#"{"oracle_id":"4457ed35-7c10-48c8-9776-456485fdf070","name":"Maker","impl_status":"Full","faces":[{"name":"Maker","oracle_fingerprint":"e3b0c44298fc1c149afbf4c8996fb924","abilities":[{"Spell":{"effects":[{"CreateToken":{"token":{"Named":"treasure"}}}]}}]}]}"#;
        let found = errors(&[source("cards/maker.json", card)]);
        assert!(
            found.iter().any(|e| e.contains(
                "faces[0].abilities[0].Spell.effects[0].CreateToken.token: unknown token `treasure`"
            )),
            "{found:#?}"
        );
    }

    #[test]
    fn canonical_text_ends_with_a_newline_and_reads_back() {
        let card: Card = parse_json("x", BOLT).unwrap();
        let text = canonical(&card);
        assert!(text.ends_with("}\n"));
        assert_eq!(parse_json::<Card>("x", &text).unwrap(), card);
    }

    #[test]
    fn a_directory_loads_recursively_and_names_files_with_the_directory() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("cards");
        std::fs::create_dir_all(root.join("b")).unwrap();
        std::fs::write(root.join("b").join("lightning_bolt.json"), BOLT).unwrap();
        std::fs::write(root.join("notes.txt"), "ignored").unwrap();
        let library = Library::load_dir(&root).unwrap();
        assert_eq!(library.cards().count(), 1);
        assert_eq!(
            library.file_of("4457ed35-7c10-48c8-9776-456485fdf070"),
            Some("cards/b/lightning_bolt.json")
        );
        std::fs::write(root.join("broken.json"), "{").unwrap();
        let error = Library::load_dir(&root).unwrap_err().to_string();
        assert!(error.contains("cards/broken.json: "), "{error}");
        assert!(Library::load_dir(&root.join("missing")).is_err());
    }
}
