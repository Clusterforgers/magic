//! The deck check: whether a deck is legal in its format, how far the game plays each of its cards,
//! and the two hashes a save stores. One pure function, [`deck_report`], serves
//! the server, the CLI and the tests (`docs/deck-check.md`).
//!
//! The report keeps "illegal" (`legality`) apart from "not implemented" (`cards`), reports every
//! zone, and counts the sideboard and the companion like any other card when it decides the state.

mod companion;
mod hashes;
mod legality;
mod stored;

use std::collections::{BTreeMap, BTreeSet};

use mtg_core::color::ColorSet;
use serde::{Deserialize, Serialize};

use crate::draft::ReadState;
use crate::load::Library;
use crate::proposal::{ClauseReport, ClauseState};
use crate::support::{Caps, PrintedCard, Reason, Support, SupportRecord, by_owner_hand};

pub use hashes::{coverage_hash, deck_hash};
pub use legality::{Issue, IssueCode, SUPPORTED_FORMATS, can_pair, is_supported_format};
pub use stored::StoredCheck;

/// A part of a deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum DeckZone {
    /// The main deck.
    Main,
    /// The sideboard.
    Sideboard,
    /// The command zone: the commanders of a Commander deck.
    Commander,
    /// The companion.
    Companion,
    /// The Attraction deck (CR 717.2), a supplementary deck outside the main deck.
    Attractions,
    /// The Contraption deck (Unstable), a supplementary deck outside the main deck.
    Contraptions,
    /// The sticker sheets (CR 123.2a), of which three are chosen at random as the game begins.
    Stickers,
}

impl DeckZone {
    /// Every zone, in the order a report lists them.
    pub const ALL: [DeckZone; 7] = [
        DeckZone::Main,
        DeckZone::Sideboard,
        DeckZone::Commander,
        DeckZone::Companion,
        DeckZone::Attractions,
        DeckZone::Contraptions,
        DeckZone::Stickers,
    ];

    /// The zone's name on the wire and in the hash.
    pub const fn keyword(self) -> &'static str {
        match self {
            DeckZone::Main => "main",
            DeckZone::Sideboard => "sideboard",
            DeckZone::Commander => "commander",
            DeckZone::Companion => "companion",
            DeckZone::Attractions => "attractions",
            DeckZone::Contraptions => "contraptions",
            DeckZone::Stickers => "stickers",
        }
    }
}

/// Copies of one card in one zone. Printings are not part of a deck for the check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckLine {
    /// The zone.
    pub zone: DeckZone,
    /// The oracle id in its canonical lower-case, hyphenated form.
    pub oracle_id: String,
    /// How many copies.
    pub count: u32,
}

/// Scryfall's verdict on a card in one format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Legality {
    /// Legal.
    Legal,
    /// Not legal (not in the format's card pool).
    NotLegal,
    /// Legal, but at most one copy.
    Restricted,
    /// Banned.
    Banned,
    /// A keyword this crate does not know.
    Unknown,
}

impl Legality {
    /// Reads a Scryfall legality keyword (`legal`, `not_legal`, `restricted`, `banned`).
    pub fn parse(keyword: &str) -> Legality {
        match keyword {
            "legal" => Legality::Legal,
            "not_legal" => Legality::NotLegal,
            "restricted" => Legality::Restricted,
            "banned" => Legality::Banned,
            _ => Legality::Unknown,
        }
    }
}

/// What the check needs to know of one oracle card besides its rules file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardFacts {
    /// The imported card: names, type lines, text and keywords; also what support is judged against.
    pub printed: PrintedCard,
    /// The card's color identity.
    pub color_identity: ColorSet,
    /// Scryfall's legality per format, by the format's lower-case key.
    pub legalities: BTreeMap<String, Legality>,
}

/// How many copies of a deck's cards are in each [`Support`] state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Counts {
    /// All copies.
    pub total: u32,
    /// Copies of `verified` cards.
    pub verified: u32,
    /// Copies of `read` cards: drafts a player approved, which the game runs like `verified` ones. A check stored
    /// before the Read tier has none.
    #[serde(default)]
    pub read: u32,
    /// Copies of `forge` cards: trusted translations of Forge scripts, which the game runs like `read` ones. A check
    /// stored before this tier has none.
    #[serde(default)]
    pub forge: u32,
    /// Copies of `unverified` cards: whole drafts waiting for their first read, which the game runs like `read` ones. A
    /// check stored before this tier has none.
    #[serde(default)]
    pub unverified: u32,
    /// Copies of `partial` cards.
    pub partial: u32,
    /// Copies of `manual` cards.
    pub manual: u32,
    /// Copies of `stale` cards, which count as manual until reviewed.
    pub stale: u32,
    /// Copies of `unplayable` cards.
    pub unplayable: u32,
}

impl Counts {
    fn add(&mut self, support: Support, copies: u32) {
        self.total = self.total.saturating_add(copies);
        let slot = match support {
            Support::Verified => &mut self.verified,
            Support::Read => &mut self.read,
            Support::Forge => &mut self.forge,
            Support::Unverified => &mut self.unverified,
            Support::Partial => &mut self.partial,
            Support::Manual => &mut self.manual,
            Support::Stale => &mut self.stale,
            Support::Unplayable => &mut self.unplayable,
        };
        *slot = slot.saturating_add(copies);
    }
}

/// The counts of one zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ZoneCounts {
    /// The zone.
    pub zone: DeckZone,
    /// Its copies by support state.
    pub counts: Counts,
}

/// How the game runs a deck's cards. Legality is apart ([`Summary::legal`]): it warns and never keeps a deck from a
/// game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum DeckState {
    /// Every card of every zone is `verified`.
    Verified,
    /// Every card of every zone is `verified`, `read`, `forge` or `unverified`, at least one not `verified`: the game
    /// runs all of it, part of it on the reads of players, translated from Forge or not yet read.
    Read,
    /// Some cards the game does not run whole (no rules, `partial`, `unplayable`, unknown); the table resolves them by
    /// hand.
    ManualPlay,
    /// Kept for checks stored before legality became a warning: no report is in this state.
    Blocked,
    /// Kept for older clients: no report and no deck is in this state.
    Unchecked,
}

impl DeckState {
    /// The state of a deck from its copies by support state.
    pub fn of(counts: &Counts) -> DeckState {
        let runs_whole = counts
            .verified
            .saturating_add(counts.read)
            .saturating_add(counts.forge)
            .saturating_add(counts.unverified);
        if runs_whole < counts.total {
            DeckState::ManualPlay
        } else if runs_whole > counts.verified {
            DeckState::Read
        } else {
            DeckState::Verified
        }
    }
}

/// The counts of a report and the state they give.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Summary {
    /// The format the deck was checked in.
    pub format: String,
    /// `manual_play` if some card is not run whole, `read` if some run whole without being verified, otherwise
    /// `verified`; never `blocked`.
    pub state: DeckState,
    /// Whether the deck has no legality issue in the format, or at the table, it was judged for. An illegal deck is a
    /// warning and still goes to a game. A check stored before this field reads as legal.
    #[serde(default = "legal_by_default")]
    pub legal: bool,
    /// Copies by support state across all zones.
    pub counts: Counts,
    /// The same per zone, for the zones that hold cards.
    pub zones: Vec<ZoneCounts>,
    /// How many legality issues the deck has.
    pub issues: u32,
    /// How many distinct cards of the deck, in any zone, are drafts that wait for a player to read them: the draft is
    /// `pending`, new or changed since its last read; a whole one runs as `unverified` until then. A check stored before the Read
    /// tier has none.
    #[serde(default)]
    pub to_read: u32,
}

/// A printed clause that a draft reads back as other text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReadDiffers {
    /// Which face the clause is in.
    pub face: usize,
    /// Where in that face's oracle text.
    pub span: crate::card::Span,
    /// The clause as printed.
    pub printed: String,
    /// The engine's own English for the ability that stands for it.
    pub written: String,
}

/// One card of a deck as the report shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReportCard {
    /// The oracle id.
    pub oracle_id: String,
    /// The card's name; the oracle id for a card the database does not hold.
    pub name: String,
    /// The zone this line sits in.
    pub zone: DeckZone,
    /// Copies in that zone.
    pub count: u32,
    /// How far the game plays the card.
    pub support: Support,
    /// The read state of the card's draft, which decides it once approved; left out while the card has no such draft
    /// (`Library::draft_state`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub draft: Option<ReadState>,
    /// The clauses the card's draft reads back as other text, each beside the engine's words: what a reader compares
    /// before marking a draft correct. Empty for a card whose draft is not marked as differing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ReadDiffers>>", optional))]
    pub differs: Vec<ReadDiffers>,
    /// The clauses left to the table, each with the span of oracle text it covers and the words it quotes.
    pub reasons: Vec<Reason>,
    /// The card's oracle text, faces joined by a line break, for a card the game leaves to the table whole: one it
    /// does not run whole with no clause of its own. Left out otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub whole_text: Option<String>,
    /// Whether the deck's owner marked the card "play by hand": it is then `manual` whatever its rules, with
    /// [`crate::support::OWNER_BY_HAND`] as its reason. Left out while false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub by_hand: bool,
}

/// The result of checking a deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DeckReport {
    /// SHA-256 over the deck's `(zone, oracle id, count)`; see [`deck_hash`].
    pub deck_hash: String,
    /// SHA-256 over the `(oracle id, support fingerprint)` of its cards; see [`coverage_hash`].
    pub coverage_hash: String,
    /// The format the deck was checked in.
    pub format: String,
    /// Why the deck is not legal in its format; empty if it is.
    pub legality: Vec<Issue>,
    /// The cards by zone (main, sideboard, commander, companion), each zone by name.
    pub cards: Vec<ReportCard>,
    /// The counts and the state.
    pub summary: Summary,
}

impl DeckReport {
    /// Whether the deck is legal and every card of it is `verified`.
    pub fn is_clean(&self) -> bool {
        self.summary.state == DeckState::Verified && self.summary.legal
    }

    /// Replaces the legality, as a table's rules judge it, and the summary with it: `issues` counts them and `legal`
    /// says whether none is left; the state does not depend on them.
    pub fn set_legality(&mut self, legality: Vec<Issue>) {
        self.summary.issues = u32::try_from(legality.len()).unwrap_or(u32::MAX);
        self.summary.legal = legality.is_empty();
        self.legality = legality;
    }
}

const fn legal_by_default() -> bool {
    true
}

/// Sums the copies of each `(zone, oracle id)`, in the case the ids are stored in.
fn merged(lines: &[DeckLine]) -> BTreeMap<(DeckZone, String), u32> {
    let mut merged = BTreeMap::new();
    for line in lines.iter().filter(|line| line.count > 0) {
        let copies = merged
            .entry((line.zone, line.oracle_id.to_ascii_lowercase()))
            .or_insert(0u32);
        *copies = copies.saturating_add(line.count);
    }
    merged
}

/// The name a report shows for a card; the oracle id when the card is not known.
fn name_of<'a>(facts: Option<&'a CardFacts>, oracle_id: &'a str) -> &'a str {
    facts.map_or(oracle_id, |facts| facts.printed.name.as_str())
}

/// The support record and the draft state of each distinct card of a deck, by oracle id; a card the database lacks has
/// no record.
type Judged = (
    BTreeMap<String, Option<SupportRecord>>,
    BTreeMap<String, (ReadState, Vec<ReadDiffers>)>,
);

/// Decides every distinct card of `deck`: its support, and the state of its draft while it has one that matters. A
/// card of `by_hand` is `manual` by its owner's choice ([`by_owner_hand`]), and its draft no longer matters.
fn judge(
    deck: &BTreeMap<(DeckZone, String), u32>,
    by_hand: &BTreeSet<String>,
    cards: &BTreeMap<String, CardFacts>,
    library: &Library,
    caps: &Caps,
) -> Judged {
    let mut supports = BTreeMap::new();
    let mut drafts = BTreeMap::new();
    for (_, id) in deck.keys() {
        if supports.contains_key(id) {
            continue;
        }
        let facts = cards.get(id);
        let chosen = by_hand.contains(id);
        let record = facts.map(|facts| library.support(&facts.printed, caps));
        let record = if chosen {
            record.as_ref().map(by_owner_hand)
        } else {
            record
        };
        supports.insert(id.clone(), record);
        if !chosen
            && let Some(facts) = facts
            && let Some(read) = library.draft_state(&facts.printed, caps)
        {
            drafts.insert(
                id.clone(),
                (read, library.read_differs(&facts.printed, caps)),
            );
        }
    }
    (supports, drafts)
}

/// The clauses a card's draft marked as differing reads back as other text, as its read sheet shows them (kept per library by
/// [`Library::read_differs`]).
pub fn differs_of(library: &Library, printed: &PrintedCard, caps: &Caps) -> Vec<ReadDiffers> {
    library.read_differs(printed, caps)
}

/// The clauses a draft reads back as other text in the words of the deck check: the printed stretch and the wording.
pub(crate) fn shown_differs(printed: &PrintedCard, clauses: Vec<ClauseReport>) -> Vec<ReadDiffers> {
    clauses
        .into_iter()
        .filter_map(|clause| {
            let words = crate::read::printed_words(printed, &clause);
            match clause.state {
                ClauseState::Differs { written, .. } => Some(ReadDiffers {
                    face: clause.face,
                    span: clause.span,
                    printed: words,
                    written,
                }),
                _ => None,
            }
        })
        .collect()
}

/// The oracle text of face `face` of `card`.
fn face_text(card: Option<&PrintedCard>, face: usize) -> Option<&str> {
    Some(card?.faces.get(face)?.oracle_text.as_str())
}

/// The oracle text of every face of `card` joined by line breaks; `None` when it has none.
fn whole_text(card: Option<&PrintedCard>) -> Option<String> {
    let texts: Vec<&str> = card?
        .faces
        .iter()
        .map(|face| face.oracle_text.trim())
        .filter(|text| !text.is_empty())
        .collect();
    (!texts.is_empty()).then(|| texts.join("\n"))
}

/// The cards of a deck as the report lists them: by zone, each zone by name.
fn report_cards(
    deck: &BTreeMap<(DeckZone, String), u32>,
    by_hand: &BTreeSet<String>,
    cards: &BTreeMap<String, CardFacts>,
    (supports, drafts): &Judged,
) -> Vec<ReportCard> {
    let mut reported: Vec<ReportCard> = Vec::new();
    for zone in DeckZone::ALL {
        let mut in_zone: Vec<ReportCard> = deck
            .iter()
            .filter(|((z, _), _)| *z == zone)
            .map(|((_, id), count)| {
                let record = supports.get(id).and_then(Option::as_ref);
                let printed = cards.get(id).map(|facts| &facts.printed);
                let (support, reasons): (Support, Vec<Reason>) = match record {
                    Some(record) => (
                        record.support,
                        record
                            .clauses
                            .iter()
                            .map(|clause| Reason::quoting(clause, face_text(printed, clause.face)))
                            .collect(),
                    ),
                    None => (
                        Support::Unplayable,
                        vec![Reason {
                            face: 0,
                            span: crate::card::Span { start: 0, end: 0 },
                            text: "the card is not in the card database".to_owned(),
                            quote: String::new(),
                        }],
                    ),
                };
                let whole_text = (reasons.is_empty() && !support.runs_whole())
                    .then(|| whole_text(printed))
                    .flatten();
                ReportCard {
                    oracle_id: id.clone(),
                    name: name_of(cards.get(id), id).to_owned(),
                    zone,
                    count: *count,
                    support,
                    draft: drafts.get(id).map(|(read, _)| *read),
                    differs: drafts
                        .get(id)
                        .map_or_default(|(_, differs)| differs.clone()),
                    reasons,
                    whole_text,
                    by_hand: by_hand.contains(id) && support == Support::Manual,
                }
            })
            .collect();
        in_zone.sort_by_cached_key(|card| (card.name.to_lowercase(), card.oracle_id.clone()));
        reported.extend(in_zone);
    }
    reported
}

/// The copies of a deck by support state, overall and per zone for the zones that hold cards.
fn count_zones(reported: &[ReportCard]) -> (Counts, Vec<ZoneCounts>) {
    let mut counts = Counts::default();
    let mut zones = Vec::new();
    for zone in DeckZone::ALL {
        let mut zone_counts = Counts::default();
        for card in reported.iter().filter(|card| card.zone == zone) {
            zone_counts.add(card.support, card.count);
            counts.add(card.support, card.count);
        }
        if zone_counts.total > 0 {
            zones.push(ZoneCounts {
                zone,
                counts: zone_counts,
            });
        }
    }
    (counts, zones)
}

/// Checks a deck: its legality in `format`, the support of each card and the hashes of the marker.
///
/// `cards` holds the facts of every card the database knows, keyed by oracle id in lower case; a
/// card of `lines` it lacks is reported as unplayable and as a legality issue. `library` and `caps`
/// decide each card's support (`Library::support`) and the read state of its draft
/// (`Library::draft_state`): the report depends on nothing else, so the same deck gives the same
/// report anywhere and a change of rules or engine shows in `coverage_hash`.
pub fn deck_report(
    format: &str,
    lines: &[DeckLine],
    cards: &BTreeMap<String, CardFacts>,
    library: &Library,
    caps: &Caps,
) -> DeckReport {
    deck_report_by_hand(format, lines, &BTreeSet::new(), cards, library, caps)
}

/// [`deck_report`] for a deck whose owner plays the cards of `by_hand` (oracle ids) by hand: each is `manual` with
/// [`crate::support::OWNER_BY_HAND`] as its reason and `by_hand` set, its draft is not counted to read, and the choice
/// shows in `coverage_hash`. A card the database lacks, or one the engine cannot host, keeps its state.
pub fn deck_report_by_hand(
    format: &str,
    lines: &[DeckLine],
    by_hand: &BTreeSet<String>,
    cards: &BTreeMap<String, CardFacts>,
    library: &Library,
    caps: &Caps,
) -> DeckReport {
    let deck = merged(lines);
    let by_hand: BTreeSet<String> = by_hand.iter().map(|id| id.to_ascii_lowercase()).collect();
    let judged = judge(&deck, &by_hand, cards, library, caps);
    let coverage: Vec<(String, String)> = judged
        .0
        .iter()
        .map(|(id, record)| {
            let fingerprint = record
                .as_ref()
                .map_or_else(|| "unknown".to_owned(), |record| record.fingerprint.clone());
            (id.clone(), fingerprint)
        })
        .collect();
    let reported = report_cards(&deck, &by_hand, cards, &judged);
    let to_read = judged
        .1
        .values()
        .filter(|(read, _)| *read == ReadState::Pending)
        .count();

    let mut legality = legality::check(format, &deck, cards);
    legality.extend(companion::issues(format, &deck, cards, library, caps));
    let (counts, zones) = count_zones(&reported);
    DeckReport {
        deck_hash: hashes::deck_hash_of(&deck),
        coverage_hash: coverage_hash(&coverage),
        format: format.to_owned(),
        summary: Summary {
            format: format.to_owned(),
            state: DeckState::of(&counts),
            legal: legality.is_empty(),
            counts,
            zones,
            issues: u32::try_from(legality.len()).unwrap_or(u32::MAX),
            to_read: u32::try_from(to_read).unwrap_or(u32::MAX),
        },
        legality,
        cards: reported,
    }
}
