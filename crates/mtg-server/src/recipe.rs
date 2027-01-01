//! The serializable recipe that rebuilds a game's [`GameSetup`] after a restart.
//!
//! A `GameSetup` holds an `Arc<dyn FormatRules>` and whole card definitions, so it cannot be stored.
//! The recipe names what it was made from instead (format, seed, one deck reference per seat) and is
//! the only way the server builds a setup, for a new game and for a resumed one alike. Its JSON form
//! is stored in `games.recipe`, so field and variant names are an on-disk contract.
//!
//! A deck reference names a deck by id or by the oracle ids of its cards, so the recipe also keeps a
//! [`DeckFingerprint`] of every seat's cards as they were when the game was created, and building the
//! setup again refuses a deck that no longer matches: a stored event log must never replay under
//! other cards. The fingerprint covers the definitions the engine is given, so an edited card
//! record, a changed rules file and a change in what the engine runs all fail a resume.
//!
//! A deck of oracle ids is built from a [`Catalog`] of definitions that the caller assembled
//! beforehand (`CardSource`), since assembling reads the card database and the recipe does no IO.

mod fingerprint;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::attraction::Lights;
use mtg_core::house::HouseRules;
use mtg_engine::GameSetup;
use mtg_engine::error::SetupError;
use mtg_engine::format::{Commander, FormatRules, Normal};
use mtg_engine::un33_attractions::AttractionCard;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use fingerprint::{DeckFingerprint, FINGERPRINT_VERSION, FingerprintError};

use crate::cards::with_printings;
use crate::demo;

/// The format a game follows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatKind {
    /// Constructed 60-card games.
    #[default]
    Normal,
    /// Commander: a 100-card singleton deck led by its commanders, played from a command zone.
    Commander,
}

impl FormatKind {
    /// The format key on the wire, as `POST /api/games` takes it and `GET /api/lobbies` lists it.
    pub const fn as_str(self) -> &'static str {
        match self {
            FormatKind::Normal => "normal",
            FormatKind::Commander => "commander",
        }
    }

    /// The format with this wire key.
    pub fn parse(key: &str) -> Option<FormatKind> {
        [FormatKind::Normal, FormatKind::Commander]
            .into_iter()
            .find(|kind| kind.as_str() == key)
    }

    /// The engine's rules of the format.
    pub fn rules(self) -> Arc<dyn FormatRules> {
        match self {
            FormatKind::Normal => Arc::new(Normal),
            FormatKind::Commander => Arc::new(Commander),
        }
    }
}

/// Where one seat's cards come from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeckRef {
    /// A built-in demo deck, by its id.
    Demo {
        /// The id in [`demo::all`].
        id: String,
    },
    /// A deck of cards named by their Scryfall oracle ids, one entry per card in the deck, in deck
    /// order. The definitions come from the card database and the rules files.
    Oracle {
        /// The oracle id of every card of the library, copies repeated.
        cards: Vec<String>,
        /// The oracle ids of the seat's commanders, one or a pair of partners; left out of the stored
        /// form for a deck without any, which is also how a recipe stored before Commander reads.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        commanders: Vec<String>,
        /// The oracle id of the seat's companion (CR 702.139), a card the game keeps outside it; left out
        /// of the stored form for a deck without one, which is also how a recipe stored before the
        /// companion reads.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        companion: Option<String>,
        /// The printing each deck line chose, one entry for every card of `cards`, then of `commanders`, then the
        /// companion, `None` for a card whose line named none; it only labels the card for the table's art
        /// (`ObjectView.identity`) and changes nothing the game does. Left out of the stored form when no card has
        /// one, which is also how a recipe stored before printings reads; a short list leaves the rest without.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        printings: Vec<Option<String>>,
        /// The oracle ids of the cards the deck's owner plays by hand, once each: every copy of them is the card's
        /// printed side with its text left to the table ([`Catalog::with_by_hand`]). Left out of the stored form
        /// while empty, which is also how a recipe stored before the choice reads.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        by_hand: Vec<String>,
        /// The seat's Attraction deck (CR 717.2), top card first, each card with the numbers lit up on the printing
        /// its line chose; left out of the stored form for a deck without one, which is also how a recipe stored
        /// before Attractions reads.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attractions: Vec<AttractionRef>,
        /// The oracle ids of the seat's Contraption deck (Unstable), top card first; left out of the stored form for a deck
        /// without one, which is also how a recipe stored before Contraptions reads.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        contraptions: Vec<String>,
        /// The oracle ids of the seat's sticker sheets (CR 123); left out of the stored form for a deck without any,
        /// which is also how a recipe stored before stickers reads.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        stickers: Vec<String>,
        /// The oracle ids of a Delves hero's Satchel cards, castable from the command zone; left out of the stored form
        /// while empty, which is also how a recipe stored before the Satchel reads.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        satchel: Vec<String>,
        /// What the table was told of the deck when the recipe was written, so a lobby that comes back after a restart
        /// tells it alike; it changes nothing the game does. Left out while none, which is also how a recipe stored
        /// before it reads.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<Box<DeckNote>>,
    },
}

/// What the table is told of a deck of oracle ids, as a recipe keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckNote {
    /// The deck's name as the table sees it; the label of a deck drawn at random.
    pub name: String,
    /// The deck's format key.
    pub format: String,
    /// Copies of the main deck's cards that are not verified.
    #[serde(default)]
    pub manual_cards: u32,
    /// How many rules of the table's format the deck breaks.
    #[serde(default)]
    pub warnings: u32,
    /// The real name of a deck drawn at random, told at the start; left out for a deck chosen by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<String>,
    /// Whether the list is public (an unchanged precon); left out while not, which is also how a recipe stored before
    /// public lists reads.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub public: bool,
}

/// One card of a stored Attraction deck: its oracle id and the numbers lit up on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttractionRef {
    /// The card's oracle id.
    pub oracle_id: String,
    /// The numbers lit up, ascending.
    pub lights: Vec<u8>,
}

impl DeckRef {
    /// A deck of oracle ids without commanders, a companion or printings.
    pub fn oracle(cards: Vec<String>) -> DeckRef {
        DeckRef::Oracle {
            cards,
            commanders: Vec::new(),
            companion: None,
            printings: Vec::new(),
            by_hand: Vec::new(),
            attractions: Vec::new(),
            contraptions: Vec::new(),
            stickers: Vec::new(),
            satchel: Vec::new(),
            note: None,
        }
    }

    /// The oracle ids of the cards the deck's owner plays by hand; none for a built-in deck.
    pub fn by_hand(&self) -> &[String] {
        match self {
            DeckRef::Oracle { by_hand, .. } => by_hand,
            DeckRef::Demo { .. } => &[],
        }
    }
}

/// A card whose picture the table shows: the card and the printing a deck line chose for it, if any.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CardArt {
    /// The card's oracle id.
    pub oracle_id: String,
    /// The printing the line chose; none shows the card's newest paper printing.
    pub printing: Option<String>,
}

impl fmt::Display for DeckRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeckRef::Demo { id } => write!(f, "demo deck {id:?}"),
            DeckRef::Oracle {
                cards,
                commanders,
                companion,
                ..
            } => {
                write!(f, "deck of {} cards", cards.len())?;
                if !commanders.is_empty() {
                    write!(f, " and {} commander(s)", commanders.len())?;
                }
                if companion.is_some() {
                    write!(f, " and a companion")?;
                }
                write!(f, " by oracle id")
            }
        }
    }
}

/// Assembled card definitions by oracle id: what a deck of oracle ids is built from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    cards: BTreeMap<String, Arc<CardDefinition>>,
    conjured: BTreeMap<String, Arc<CardDefinition>>,
    by_hand: BTreeMap<String, Arc<CardDefinition>>,
}

impl Catalog {
    /// A catalog of these cards.
    pub fn new(cards: impl IntoIterator<Item = (String, Arc<CardDefinition>)>) -> Catalog {
        Catalog {
            cards: cards.into_iter().collect(),
            conjured: BTreeMap::new(),
            by_hand: BTreeMap::new(),
        }
    }

    /// The catalog with the definitions of the cards an owner plays by hand, by oracle id: a seat whose deck names a
    /// card in [`DeckRef::by_hand`] plays every copy of it as this definition.
    #[must_use]
    pub fn with_by_hand(
        mut self,
        cards: impl IntoIterator<Item = (String, Arc<CardDefinition>)>,
    ) -> Catalog {
        self.by_hand = cards.into_iter().collect();
        self
    }

    /// The cards of a deck in deck order, as [`Catalog::deck`] gives them, with each card of `by_hand` taken from the
    /// cards played by hand; when some are missing, the ids of all of them, once each.
    fn deck_by_hand(
        &self,
        ids: &[String],
        by_hand: &[String],
    ) -> Result<Vec<Arc<CardDefinition>>, Vec<String>> {
        let mut cards = self.deck(ids)?;
        let mut missing: Vec<String> = Vec::new();
        for (card, id) in cards.iter_mut().zip(ids) {
            if !by_hand.contains(id) {
                continue;
            }
            match self.by_hand.get(id) {
                Some(manual) => *card = Arc::clone(manual),
                None if !missing.contains(id) => missing.push(id.clone()),
                None => {}
            }
        }
        if missing.is_empty() {
            Ok(cards)
        } else {
            Err(missing)
        }
    }

    /// The catalog with the cards that the decks' cards can conjure, by the name a conjure asks for.
    #[must_use]
    pub fn with_conjured(
        mut self,
        conjured: impl IntoIterator<Item = (String, Arc<CardDefinition>)>,
    ) -> Catalog {
        self.conjured = conjured.into_iter().collect();
        self
    }

    /// The cards that can be conjured, by name.
    pub fn conjured(&self) -> &BTreeMap<String, Arc<CardDefinition>> {
        &self.conjured
    }

    /// The card with this oracle id.
    pub fn get(&self, id: &str) -> Option<&Arc<CardDefinition>> {
        self.cards.get(id)
    }

    /// How many cards the catalog holds.
    pub fn len(&self) -> usize {
        self.cards.len()
    }

    /// Whether the catalog holds no card.
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// The cards of a deck in deck order, copies sharing one definition; when some are missing, the
    /// ids of all of them, once each.
    fn deck(&self, ids: &[String]) -> Result<Vec<Arc<CardDefinition>>, Vec<String>> {
        let mut missing: Vec<String> = Vec::new();
        let mut cards = Vec::with_capacity(ids.len());
        for id in ids {
            match self.cards.get(id) {
                Some(card) => cards.push(Arc::clone(card)),
                None if !missing.contains(id) => missing.push(id.clone()),
                None => {}
            }
        }
        if missing.is_empty() {
            Ok(cards)
        } else {
            Err(missing)
        }
    }
}

/// The cards one seat's deck names.
pub(crate) struct SeatCards {
    pub(crate) library: Vec<Arc<CardDefinition>>,
    pub(crate) commanders: Vec<Arc<CardDefinition>>,
    pub(crate) companion: Option<Arc<CardDefinition>>,
    pub(crate) attractions: Vec<AttractionCard>,
    pub(crate) contraptions: Vec<Arc<CardDefinition>>,
    pub(crate) stickers: Vec<Arc<CardDefinition>>,
    pub(crate) satchel: Vec<Arc<CardDefinition>>,
}

impl SeatCards {
    /// What the recipe remembers of these cards.
    pub(crate) fn fingerprint(&self) -> Result<DeckFingerprint, FingerprintError> {
        DeckFingerprint::of_seat_all(
            &self.library,
            &self.commanders,
            self.companion.as_ref(),
            &self.attractions,
            &self.contraptions,
            &self.stickers,
            &self.satchel,
        )
    }
}

/// The cards of a stored Attraction deck, each with its lights.
fn attraction_cards(
    catalog: &Catalog,
    seat: usize,
    attractions: &[AttractionRef],
    by_hand: &[String],
) -> Result<Vec<AttractionCard>, RecipeError> {
    let ids: Vec<String> = attractions
        .iter()
        .map(|card| card.oracle_id.clone())
        .collect();
    let cards = catalog
        .deck_by_hand(&ids, by_hand)
        .map_err(|ids| RecipeError::UnknownCards { seat, ids })?;
    Ok(cards
        .into_iter()
        .zip(attractions)
        .map(|(card, stored)| AttractionCard {
            card,
            lights: Lights::of(stored.lights.iter().map(|n| u32::from(*n))),
        })
        .collect())
}

/// The free mulligans a recipe without a value for them was made with: one in Commander, none in Normal, whatever the
/// number of players.
const fn unwritten_free_mulligans(format: FormatKind) -> u32 {
    match format {
        FormatKind::Commander => 1,
        FormatKind::Normal => 0,
    }
}

/// Everything needed to rebuild a game's [`GameSetup`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameRecipe {
    /// The format's rules.
    pub format: FormatKind,
    /// What the creator set in place of the format's values; left out of the stored form while none is set,
    /// which is also how a recipe stored before house rules reads.
    #[serde(default, skip_serializing_if = "HouseRules::is_empty")]
    pub house_rules: HouseRules,
    /// Seed for shuffles and the first-player roll.
    pub seed: u64,
    /// One deck per seat, in seat order.
    pub decks: Vec<DeckRef>,
    /// What each seat's deck held when the game was created, in seat order. Empty for a recipe made
    /// without them or stored before they existed; such a recipe builds without a check.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fingerprints: Vec<DeckFingerprint>,
    /// The `read_hash` of the draft each card plays on, by oracle id: the cards that run on a read (a player's or
    /// Forge's) when the game started. Resume and replay build exactly these cards whatever the verdicts are now;
    /// left out of the stored form while empty, which is also how a recipe stored before the read tier reads.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reads: BTreeMap<String, String>,
    /// The cards that the decks' cards can conjure, by name, with the fingerprint of each as it was when the game was
    /// created; a replay builds exactly these and refuses a game whose card changed. Left out while empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub conjured: BTreeMap<String, DeckFingerprint>,
    /// The seats a server-side bot plays and how well (`bots.rs`), which a resumed game hands to a bot again. Left out
    /// while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bots: Vec<crate::bots::BotSeat>,
    /// The Delves fight the game is (`docs/delves.md`): the seats' emblems, Spirit rule and boss phases, laid over the
    /// decks whenever the game is built. Left out while none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign: Option<mtg_campaign::FightPlan>,
}

/// The fingerprint of each conjurable card, by name.
pub(crate) fn fingerprints_of(
    cards: &BTreeMap<String, Arc<CardDefinition>>,
) -> Result<BTreeMap<String, DeckFingerprint>, FingerprintError> {
    cards
        .iter()
        .map(|(name, card)| {
            Ok((
                name.clone(),
                DeckFingerprint::of(std::slice::from_ref(card))?,
            ))
        })
        .collect()
}

/// The pinned reads of several decks as one map; where two decks pin the same card the first wins.
pub(crate) fn merged_reads<'a>(
    decks: impl IntoIterator<Item = &'a BTreeMap<String, String>>,
) -> BTreeMap<String, String> {
    let mut merged = BTreeMap::new();
    for reads in decks {
        for (card, hash) in reads {
            merged.entry(card.clone()).or_insert_with(|| hash.clone());
        }
    }
    merged
}

/// Why a recipe does not describe a playable game.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RecipeError {
    /// A seat names a deck the server does not have.
    #[error("seat {seat}: no built-in deck {id:?}")]
    UnknownDeck {
        /// The seat.
        seat: usize,
        /// The id that matched nothing.
        id: String,
    },
    /// A seat's deck of oracle ids names cards the catalog does not hold.
    #[error("seat {seat}: no card for the oracle id(s) {}", ids.join(", "))]
    UnknownCards {
        /// The seat.
        seat: usize,
        /// Every oracle id the catalog lacks, once each, in deck order.
        ids: Vec<String>,
    },
    /// A seat's deck no longer holds the cards the game was created with.
    #[error(
        "the deck changed: seat {seat} ({deck}) was {stored} when the game was created and is {current} now"
    )]
    DeckChanged {
        /// The first seat whose deck differs.
        seat: usize,
        /// The deck that seat plays, as the recipe names it.
        deck: String,
        /// The fingerprint stored with the recipe.
        stored: DeckFingerprint,
        /// The fingerprint of the deck as it is now.
        current: DeckFingerprint,
    },
    /// The recipe keeps fingerprints but not one per deck.
    #[error("the recipe has {decks} decks but {fingerprints} deck fingerprints")]
    FingerprintCount {
        /// Decks in the recipe.
        decks: usize,
        /// Fingerprints in the recipe.
        fingerprints: usize,
    },
    /// A deck could not be fingerprinted.
    #[error(transparent)]
    Fingerprint(#[from] FingerprintError),
    /// A card that a deck's card conjures is not what it was when the game was created.
    #[error(
        "the conjured card {name:?} changed: it was {stored} when the game was created and is {current} now"
    )]
    ConjuredChanged {
        /// The card's name.
        name: String,
        /// The fingerprint stored with the recipe.
        stored: DeckFingerprint,
        /// The fingerprint as it is now, or of no card when it is gone.
        current: DeckFingerprint,
    },
    /// The decks and seats do not make a valid game for the format.
    #[error("invalid game setup: {0}")]
    Setup(#[from] SetupError),
    /// The Delves fight the recipe names does not fit the campaign's content.
    #[error("the Delves fight does not build: {0}")]
    Campaign(#[from] mtg_campaign::CampaignError),
}

impl GameRecipe {
    /// A Normal-format recipe with one deck per seat and no fingerprints; a game that is being
    /// created takes them with [`GameRecipe::with_fingerprints`].
    pub fn normal(seed: u64, decks: impl IntoIterator<Item = DeckRef>) -> GameRecipe {
        GameRecipe::of(FormatKind::Normal, seed, decks)
    }

    /// A Commander recipe with one deck per seat, each naming its commanders, and no fingerprints.
    pub fn commander(seed: u64, decks: impl IntoIterator<Item = DeckRef>) -> GameRecipe {
        GameRecipe::of(FormatKind::Commander, seed, decks)
    }

    /// A recipe of `format` with one deck per seat and no fingerprints.
    pub fn of(
        format: FormatKind,
        seed: u64,
        decks: impl IntoIterator<Item = DeckRef>,
    ) -> GameRecipe {
        GameRecipe {
            format,
            house_rules: HouseRules::default(),
            seed,
            decks: decks.into_iter().collect(),
            fingerprints: Vec::new(),
            reads: BTreeMap::new(),
            conjured: BTreeMap::new(),
            bots: Vec::new(),
            campaign: None,
        }
    }

    /// The free mulligans of a table of its size (CR 103.5c), or of a fight, where a stored recipe without the value
    /// stands for another number.
    fn unstored_free_mulligans(&self) -> Option<u32> {
        let seats = self.decks.len();
        let table = if self.campaign.is_some() {
            mtg_engine::format::Delve
                .mulligan_rule(seats)
                .free_mulligans
        } else {
            mtg_engine::format::free_first_mulligan(seats)
        };
        (table != unwritten_free_mulligans(self.format)).then_some(table)
    }

    /// The form a game is stored in: it names the free mulligans of its table where none would stand for another number,
    /// and always says whether the deck lists are open, since a recipe that does not was made with hidden ones.
    pub(crate) fn to_stored(&self) -> Result<serde_json::Value, serde_json::Error> {
        let mut stored = self.clone();
        let free = &mut stored.house_rules.free_mulligans;
        *free = free.or(self.unstored_free_mulligans());
        stored.house_rules.open_decks.get_or_insert(true);
        serde_json::to_value(stored)
    }

    /// Reads a recipe as it was stored: one that names no free mulligans keeps those it was made with, and one that names
    /// those of its table has no house rule for them. So with the deck lists: hidden where nothing is said, and no house
    /// rule where they are open.
    pub(crate) fn from_stored(stored: serde_json::Value) -> Result<GameRecipe, serde_json::Error> {
        let mut recipe: GameRecipe = serde_json::from_value(stored)?;
        if let Some(table) = recipe.unstored_free_mulligans() {
            let kept = recipe
                .house_rules
                .free_mulligans
                .unwrap_or_else(|| unwritten_free_mulligans(recipe.format));
            recipe.house_rules.free_mulligans = (kept != table).then_some(kept);
        }
        let open = recipe.house_rules.open_decks.unwrap_or(false);
        recipe.house_rules.open_decks = (!open).then_some(false);
        Ok(recipe)
    }

    /// The recipe with `house_rules` laid over the format's values.
    #[must_use]
    pub fn with_house_rules(mut self, house_rules: HouseRules) -> GameRecipe {
        self.house_rules = house_rules;
        self
    }

    /// The recipe with the fingerprint of every seat's deck as the server has it now, replacing any
    /// it carried. A game takes them once, when it is created. A deck of oracle ids needs
    /// [`GameRecipe::with_fingerprints_from`].
    pub fn with_fingerprints(self) -> Result<GameRecipe, RecipeError> {
        self.with_fingerprints_from(&Catalog::default())
    }

    /// Like [`GameRecipe::with_fingerprints`], with the definitions of the oracle ids the decks name.
    pub fn with_fingerprints_from(mut self, catalog: &Catalog) -> Result<GameRecipe, RecipeError> {
        let seats = self.resolve(catalog)?;
        self.fingerprints = seats
            .iter()
            .map(SeatCards::fingerprint)
            .collect::<Result<_, _>>()?;
        self.conjured = fingerprints_of(catalog.conjured())?;
        Ok(self)
    }

    /// The oracle ids that the decks of the recipe name, commanders and companions included, once each, in the
    /// order they first appear; empty when no seat plays a deck of oracle ids, so no card database
    /// is needed.
    pub fn oracle_ids(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        self.decks
            .iter()
            .filter_map(|deck| match deck {
                DeckRef::Oracle {
                    cards,
                    commanders,
                    companion,
                    attractions,
                    contraptions,
                    stickers,
                    satchel,
                    ..
                } => Some(
                    cards
                        .iter()
                        .chain(commanders)
                        .chain(companion)
                        .chain(attractions.iter().map(|card| &card.oracle_id))
                        .chain(contraptions)
                        .chain(stickers)
                        .chain(satchel),
                ),
                DeckRef::Demo { .. } => None,
            })
            .flatten()
            .filter(|id| seen.insert(id.as_str()))
            .cloned()
            .collect()
    }

    /// The cards whose pictures the table shows, once per card and chosen printing, in the order they first appear;
    /// a line that names no printing is the card alone. Empty when no seat plays a deck of oracle ids.
    pub fn card_art(&self) -> Vec<CardArt> {
        let mut seen = BTreeSet::new();
        let mut art = Vec::new();
        for deck in &self.decks {
            let DeckRef::Oracle {
                cards,
                commanders,
                companion,
                printings,
                ..
            } = deck
            else {
                continue;
            };
            for (at, oracle_id) in cards.iter().chain(commanders).chain(companion).enumerate() {
                let printing = printings.get(at).cloned().flatten();
                if seen.insert((oracle_id.as_str(), printing.clone())) {
                    art.push(CardArt {
                        oracle_id: oracle_id.clone(),
                        printing,
                    });
                }
            }
        }
        art
    }

    /// The oracle ids that some seat's owner plays by hand, once each, in the order they first appear.
    pub fn by_hand_ids(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        self.decks
            .iter()
            .flat_map(DeckRef::by_hand)
            .filter(|id| seen.insert(id.as_str()))
            .cloned()
            .collect()
    }

    /// Whether the recipe carries fingerprints, so that [`GameRecipe::build`] checks its decks.
    pub fn is_fingerprinted(&self) -> bool {
        !self.fingerprints.is_empty()
    }

    /// The recipe without what it remembers of its cards, so it builds whatever became of them: for reading the log of a
    /// game that is over, whose events are facts, never for playing on.
    #[must_use]
    pub(crate) fn unchecked(mut self) -> GameRecipe {
        self.fingerprints = Vec::new();
        self.conjured = BTreeMap::new();
        self
    }

    /// Rebuilds the setup; the same recipe always yields the same game.
    ///
    /// A fingerprinted recipe builds only while every deck still hashes to its fingerprint, since
    /// the events stored for the game were made under the cards it was created with.
    pub fn build(&self) -> Result<GameSetup, RecipeError> {
        self.build_with(&Catalog::default())
    }

    /// Like [`GameRecipe::build`], with the definitions of the oracle ids the decks name; resume
    /// builds a game with decks of oracle ids this way, from cards assembled out of the database as
    /// it is now.
    pub fn build_with(&self, catalog: &Catalog) -> Result<GameSetup, RecipeError> {
        let seats = self.resolve(catalog)?;
        self.check(&seats)?;
        let conjured = self.conjured_cards(catalog)?;
        let mut libraries = Vec::with_capacity(seats.len());
        let mut commanders = Vec::with_capacity(seats.len());
        let mut companions = Vec::with_capacity(seats.len());
        let mut attractions = Vec::with_capacity(seats.len());
        let mut contraptions = Vec::with_capacity(seats.len());
        let mut stickers = Vec::with_capacity(seats.len());
        let mut satchels = Vec::with_capacity(seats.len());
        for seat in seats {
            libraries.push(seat.library);
            commanders.push(seat.commanders);
            companions.push(seat.companion);
            attractions.push(seat.attractions);
            contraptions.push(seat.contraptions);
            stickers.push(seat.stickers);
            satchels.push(seat.satchel);
        }
        let mut setup = GameSetup::new(self.format.rules(), self.seed, libraries)
            .with_commanders(commanders)
            .with_companions(companions)
            .with_attractions(attractions)
            .with_contraptions(contraptions)
            .with_stickers(stickers)
            .with_satchels(satchels)
            .with_house_rules(self.house_rules.clone())
            .with_conjurable(conjured);
        // Legality only warns (`docs/deck-check.md`), so the engine does not judge the decks.
        setup.validate_decks = false;
        if let Some(plan) = &self.campaign {
            setup = crate::delves::fight_setup(plan, setup)?;
        }
        setup.validate()?;
        Ok(setup)
    }

    /// The cards the game may conjure: a fingerprinted recipe takes exactly the cards it stored, each still as it
    /// was, and a recipe without fingerprints takes what the catalog holds.
    fn conjured_cards(
        &self,
        catalog: &Catalog,
    ) -> Result<Vec<(String, Arc<CardDefinition>)>, RecipeError> {
        if !self.is_fingerprinted() {
            return Ok(catalog
                .conjured()
                .iter()
                .map(|(name, card)| (name.clone(), Arc::clone(card)))
                .collect());
        }
        let mut cards = Vec::with_capacity(self.conjured.len());
        for (name, stored) in &self.conjured {
            let found = catalog.conjured().get(name);
            let current = match found {
                Some(card) => DeckFingerprint::of(std::slice::from_ref(card))?,
                None => DeckFingerprint::of(&[])?,
            };
            match found {
                Some(card) if current == *stored => cards.push((name.clone(), Arc::clone(card))),
                _ => {
                    return Err(RecipeError::ConjuredChanged {
                        name: name.clone(),
                        stored: *stored,
                        current,
                    });
                }
            }
        }
        Ok(cards)
    }

    /// The cards of every seat's deck, in seat order, before a Delves fight is laid over them.
    pub(crate) fn resolve(&self, catalog: &Catalog) -> Result<Vec<SeatCards>, RecipeError> {
        let mut seats = Vec::with_capacity(self.decks.len());
        for (seat, deck) in self.decks.iter().enumerate() {
            seats.push(match deck {
                DeckRef::Demo { id } if demo::commander_stand_in_size(id).is_some() => {
                    let size = demo::commander_stand_in_size(id).unwrap_or_default();
                    let (commander, library) = demo::commander_stand_in_of(size);
                    SeatCards {
                        library,
                        commanders: vec![commander],
                        companion: None,
                        attractions: Vec::new(),
                        contraptions: Vec::new(),
                        stickers: Vec::new(),
                        satchel: Vec::new(),
                    }
                }
                DeckRef::Demo { id } => SeatCards {
                    library: demo::find(id)
                        .ok_or_else(|| RecipeError::UnknownDeck {
                            seat,
                            id: id.clone(),
                        })?
                        .cards(),
                    commanders: Vec::new(),
                    companion: None,
                    attractions: Vec::new(),
                    contraptions: Vec::new(),
                    stickers: Vec::new(),
                    satchel: Vec::new(),
                },
                DeckRef::Oracle {
                    cards,
                    commanders,
                    companion,
                    printings,
                    by_hand,
                    attractions,
                    contraptions,
                    stickers,
                    satchel,
                    note: _,
                } => {
                    let ids: Vec<String> = cards
                        .iter()
                        .chain(commanders)
                        .chain(companion)
                        .cloned()
                        .collect();
                    let library = catalog
                        .deck_by_hand(&ids, by_hand)
                        .map_err(|ids| RecipeError::UnknownCards { seat, ids })?;
                    let mut library = with_printings(&library, printings);
                    let mut rest = library.split_off(cards.len());
                    let companion = if companion.is_some() {
                        rest.pop()
                    } else {
                        None
                    };
                    SeatCards {
                        library,
                        commanders: rest,
                        companion,
                        attractions: attraction_cards(catalog, seat, attractions, by_hand)?,
                        contraptions: catalog
                            .deck_by_hand(contraptions, by_hand)
                            .map_err(|ids| RecipeError::UnknownCards { seat, ids })?,
                        stickers: catalog
                            .deck_by_hand(stickers, by_hand)
                            .map_err(|ids| RecipeError::UnknownCards { seat, ids })?,
                        // Earned in the run, not part of the deck whose cards the owner plays by hand.
                        satchel: catalog
                            .deck(satchel)
                            .map_err(|ids| RecipeError::UnknownCards { seat, ids })?,
                    }
                }
            });
        }
        Ok(seats)
    }

    /// Compares each deck with its stored fingerprint; a recipe without fingerprints passes.
    fn check(&self, seats: &[SeatCards]) -> Result<(), RecipeError> {
        if !self.is_fingerprinted() {
            return Ok(());
        }
        if self.fingerprints.len() != seats.len() {
            return Err(RecipeError::FingerprintCount {
                decks: seats.len(),
                fingerprints: self.fingerprints.len(),
            });
        }
        let checked = self.decks.iter().zip(seats).zip(&self.fingerprints);
        for (seat, ((deck, cards), stored)) in checked.enumerate() {
            let current = cards.fingerprint()?;
            if current != *stored {
                return Err(RecipeError::DeckChanged {
                    seat,
                    deck: deck.to_string(),
                    stored: *stored,
                    current,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a recipe survives its JSON form for every seed and table size, keeps the on-disk shape stable, rebuilds the very game it describes, refuses what is not playable, and refuses a deck that no longer matches the fingerprint it was created with while a recipe stored before fingerprints still builds; a deck of oracle ids builds from a catalog, names every card the catalog lacks, fails the game when a definition changes, and plays the cards a seat's owner chose by hand from their own definitions.
    use mtg_core::color::Color;
    use mtg_engine::state::GameState;
    use rstest::rstest;
    use serde_json::json;

    use super::*;
    use crate::bots::{BotLevel, BotSeat};
    use mtg_core::ids::PlayerId;

    fn demo_decks(ids: &[&str]) -> Vec<DeckRef> {
        ids.iter()
            .map(|id| DeckRef::Demo {
                id: (*id).to_owned(),
            })
            .collect()
    }

    fn names(cards: &[Arc<CardDefinition>]) -> Vec<String> {
        cards.iter().map(|card| card.name.clone()).collect()
    }

    /// The fingerprint a deck had before a deploy gave one of its cards a different power.
    fn before_a_power_changed(id: &str) -> DeckFingerprint {
        let mut cards = demo::find(id).unwrap().cards();
        let mut card = (*cards[30]).clone();
        card.power = card.power.map(|power| power + 1);
        cards[30] = Arc::new(card);
        DeckFingerprint::of(&cards).unwrap()
    }

    fn fingerprinted(seed: u64, ids: &[&str]) -> GameRecipe {
        GameRecipe::normal(seed, demo_decks(ids))
            .with_fingerprints()
            .unwrap()
    }

    #[rstest]
    #[case::two_seats(0, &["mono-green", "mono-red"])]
    #[case::three_seats(1, &["mono-red", "mono-white", "mono-green"])]
    #[case::mirror(42, &["mono-white", "mono-white"])]
    #[case::twelve_seats(7, &["mono-green"; 12])]
    #[case::thirteen_seats(8, &["mono-red"; 13])]
    #[case::twenty_four_seats(9, &["mono-white"; 24])]
    #[case::sixty_four_seats(10, &["mono-green"; 64])]
    #[case::big_seed(u64::MAX, &["mono-green", "mono-red"])]
    #[case::seed_past_f64(9_007_199_254_740_993, &["mono-red", "mono-green"])]
    fn recipes_round_trip_through_json_and_rebuild_the_same_game(
        #[case] seed: u64,
        #[case] ids: &[&str],
    ) {
        let recipe = GameRecipe::normal(seed, demo_decks(ids));
        let text = serde_json::to_string(&recipe).unwrap();
        let back: GameRecipe = serde_json::from_str(&text).unwrap();
        assert_eq!(back, recipe);
        let value = serde_json::to_value(&recipe).unwrap();
        assert_eq!(serde_json::from_value::<GameRecipe>(value).unwrap(), recipe);

        let (first, second) = (recipe.build().unwrap(), back.build().unwrap());
        assert_eq!(first.seed, seed);
        assert_eq!(first.players.len(), ids.len());
        let hash = |setup: &GameSetup| GameState::from_setup(setup).unwrap().state_hash();
        assert_eq!(hash(&first), hash(&second));
        for (seat, id) in ids.iter().enumerate() {
            let expected = demo::find(id).unwrap().cards();
            assert_eq!(names(&first.players[seat].library), names(&expected));
        }
    }

    #[test]
    fn bot_seats_are_stored_and_read_back() {
        let mut recipe =
            GameRecipe::normal(5, demo_decks(&["mono-green", "mono-red", "mono-white"]));
        recipe.bots = vec![
            BotSeat {
                seat: PlayerId(1),
                level: BotLevel::Hard,
            },
            BotSeat {
                seat: PlayerId(2),
                level: BotLevel::Easy,
            },
        ];
        let mut stored = serde_json::to_value(&recipe).unwrap();
        assert_eq!(
            stored["bots"],
            json!([{"seat": 1, "level": "hard"}, {"seat": 2, "level": "easy"}])
        );
        assert_eq!(
            serde_json::from_value::<GameRecipe>(stored.clone()).unwrap(),
            recipe
        );
        // A recipe stored before levels names bare seats, whose bots played at random: Easy.
        stored["bots"] = json!([1, 2]);
        let older = serde_json::from_value::<GameRecipe>(stored).unwrap();
        assert!(older.bots.iter().all(|bot| bot.level == BotLevel::Easy));
        assert_eq!(older.bots[0].seat, PlayerId(1));
    }

    #[rstest]
    #[case::retired("waking_earth")]
    #[case::in_the_pool("bloodlust")]
    fn a_stored_delve_fight_keeps_the_modifier_it_rolled(#[case] stored_id: &str) {
        let mut stored = serde_json::to_value(GameRecipe::normal(
            3,
            demo_decks(&["mono-green", "mono-red"]),
        ))
        .unwrap();
        stored["campaign"] = json!({
            "node": 0,
            "heroes": [],
            "boss": {
                "boss": "b", "name": "B", "life": 40, "hand": 7, "brain": "Hard",
                "deck": [], "modifier": stored_id
            }
        });
        let recipe = serde_json::from_value::<GameRecipe>(stored).unwrap();
        let boss = recipe.campaign.unwrap().boss;
        assert_eq!(boss.modifier.as_deref(), Some(stored_id));
        assert!(
            mtg_campaign::content()
                .unwrap()
                .card(stored_id)
                .is_ok_and(|card| card.kind == mtg_campaign::content::CardKind::Encounter)
        );
    }

    #[test]
    fn the_stored_shape_is_stable() {
        let recipe = GameRecipe::normal(5, demo_decks(&["mono-green", "mono-red"]));
        assert_eq!(
            serde_json::to_value(&recipe).unwrap(),
            json!({
                "format": "normal",
                "seed": 5,
                "decks": [
                    { "kind": "demo", "id": "mono-green" },
                    { "kind": "demo", "id": "mono-red" },
                ],
            })
        );
    }

    #[rstest]
    #[case::two_seats(0, &["mono-green", "mono-red"])]
    #[case::three_seats(1, &["mono-red", "mono-white", "mono-green"])]
    #[case::mirror(42, &["mono-white", "mono-white"])]
    #[case::twelve_seats(7, &["mono-green"; 12])]
    #[case::big_seed(u64::MAX, &["mono-green", "mono-red"])]
    fn fingerprinted_recipes_round_trip_and_rebuild_the_same_game(
        #[case] seed: u64,
        #[case] ids: &[&str],
    ) {
        let recipe = fingerprinted(seed, ids);
        assert!(recipe.is_fingerprinted());
        assert_eq!(recipe.fingerprints.len(), ids.len());
        let back: GameRecipe =
            serde_json::from_str(&serde_json::to_string(&recipe).unwrap()).unwrap();
        assert_eq!(back, recipe);

        let hash = |recipe: &GameRecipe| {
            let setup = recipe.build().unwrap();
            GameState::from_setup(&setup).unwrap().state_hash()
        };
        let plain = GameRecipe::normal(seed, demo_decks(ids));
        assert_eq!(hash(&back), hash(&plain), "fingerprints change no game");
    }

    #[test]
    fn a_fingerprinted_recipe_stores_one_fingerprint_per_seat_in_seat_order() {
        let recipe = fingerprinted(5, &["mono-green", "mono-red"]);
        assert_eq!(
            serde_json::to_value(&recipe).unwrap(),
            json!({
                "format": "normal",
                "seed": 5,
                "decks": [
                    { "kind": "demo", "id": "mono-green" },
                    { "kind": "demo", "id": "mono-red" },
                ],
                "fingerprints": [
                    "v1:7cab379fe30b1810069843fcf113cbbbfa8f11784d9772bdd68b49c77e0c1ceb",
                    "v1:9f1f1eb342c24e939e463142ee4dadfd1c63ff8a9deaceda80f5ca501b26088f",
                ],
            })
        );
    }

    #[test]
    fn a_recipe_stored_before_fingerprints_existed_decodes_and_builds_unchecked() {
        let stored = json!({
            "format": "normal",
            "seed": 9,
            "decks": [
                { "kind": "demo", "id": "mono-white" },
                { "kind": "demo", "id": "mono-red" },
            ],
        });
        let recipe: GameRecipe = serde_json::from_value(stored.clone()).unwrap();
        assert!(!recipe.is_fingerprinted());
        assert!(recipe.build().is_ok());
        assert_eq!(serde_json::to_value(&recipe).unwrap(), stored);
    }

    fn with_rules() -> HouseRules {
        HouseRules {
            starting_life: Some(40),
            opening_hand_size: Some(5),
            max_hand_size: Some(mtg_core::house::HandLimit::Unlimited),
            ..HouseRules::default()
        }
    }

    #[test]
    fn a_recipe_stored_before_house_rules_decodes_with_none_and_stores_the_same_shape() {
        let stored = json!({
            "format": "normal",
            "seed": 3,
            "decks": [
                { "kind": "demo", "id": "mono-green" },
                { "kind": "demo", "id": "mono-red" },
            ],
        });
        let recipe: GameRecipe = serde_json::from_value(stored.clone()).unwrap();
        assert!(recipe.house_rules.is_empty());
        let setup = recipe.build().unwrap();
        assert!(setup.house_rules.is_empty());
        assert_eq!(serde_json::to_value(&recipe).unwrap(), stored);
    }

    #[rstest]
    fn a_new_game_has_the_free_mulligans_of_its_table_and_a_stored_one_those_it_was_made_with(
        #[values(FormatKind::Normal, FormatKind::Commander)] format: FormatKind,
        #[values(2, 3, 4)] seats: usize,
        #[values(None, Some(0), Some(1), Some(2))] set: Option<u32>,
    ) {
        let deck = match format {
            FormatKind::Normal => "mono-green".to_owned(),
            FormatKind::Commander => demo::commander_stand_in_id(100),
        };
        let house = HouseRules {
            free_mulligans: set,
            ..HouseRules::default()
        };
        let plain = GameRecipe::of(format, 1, vec![DeckRef::Demo { id: deck }; seats])
            .with_house_rules(house);
        let free = |recipe: &GameRecipe| {
            let setup = recipe.build().unwrap();
            setup.ruleset().mulligan_rule(PlayerId(0)).free_mulligans
        };
        let table = u32::from(seats > 2);
        assert_eq!(free(&plain), set.unwrap_or(table));
        let back = GameRecipe::from_stored(plain.to_stored().unwrap()).unwrap();
        assert_eq!(free(&back), free(&plain));
        if set != Some(table) {
            assert_eq!(back, plain, "the house rules are those the table set");
        }

        // Stored before the number of players counted.
        let before = set.unwrap_or(u32::from(format == FormatKind::Commander));
        let old = GameRecipe::from_stored(serde_json::to_value(&plain).unwrap()).unwrap();
        assert_eq!(free(&old), before);
        let again = GameRecipe::from_stored(old.to_stored().unwrap()).unwrap();
        assert_eq!(free(&again), before, "stored again it is the same game");
    }

    #[rstest]
    fn a_new_game_has_open_deck_lists_and_a_stored_one_those_it_was_made_with(
        #[values(FormatKind::Normal, FormatKind::Commander)] format: FormatKind,
        #[values(2, 4)] seats: usize,
        #[values(None, Some(true), Some(false))] set: Option<bool>,
    ) {
        let deck = match format {
            FormatKind::Normal => "mono-green".to_owned(),
            FormatKind::Commander => demo::commander_stand_in_id(100),
        };
        let house = HouseRules {
            open_decks: set,
            ..HouseRules::default()
        };
        let plain = GameRecipe::of(format, 1, vec![DeckRef::Demo { id: deck }; seats])
            .with_house_rules(house);
        let open = |recipe: &GameRecipe| recipe.build().unwrap().ruleset().open_decks();
        assert_eq!(open(&plain), set.unwrap_or(true));
        let back = GameRecipe::from_stored(plain.to_stored().unwrap()).unwrap();
        assert_eq!(open(&back), open(&plain));
        if set != Some(true) {
            assert_eq!(back, plain, "the house rules are those the table set");
        }

        // Stored before a recipe always said it.
        let old = GameRecipe::from_stored(serde_json::to_value(&plain).unwrap()).unwrap();
        assert_eq!(
            open(&old),
            set == Some(true),
            "hidden where nothing was said"
        );
        let again = GameRecipe::from_stored(old.to_stored().unwrap()).unwrap();
        assert_eq!(open(&again), open(&old), "stored again it is the same game");
    }

    #[rstest]
    #[case::played_with_a_free_one(None)]
    #[case::played_without(Some(0))]
    #[case::played_with_two(Some(2))]
    fn a_stored_fight_keeps_its_free_mulligans_and_stands_for_one_of_its_own(
        #[case] free: Option<u32>,
        #[values(2, 4)] seats: usize,
    ) {
        let decks = vec![
            DeckRef::Demo {
                id: demo::commander_stand_in_id(100)
            };
            seats
        ];
        let recipe = GameRecipe::commander(3, decks).with_house_rules(HouseRules {
            free_mulligans: free,
            ..HouseRules::default()
        });
        let mut stored = serde_json::to_value(recipe).unwrap();
        stored["campaign"] = json!({
            "node": 0,
            "heroes": [],
            "boss": {
                "boss": "b", "name": "B", "life": 40, "hand": 7, "brain": "Hard", "deck": []
            }
        });
        let fight = GameRecipe::from_stored(stored).unwrap();
        assert_eq!(fight.house_rules.free_mulligans, free);
        assert_eq!(fight.house_rules.open_decks, Some(false));
        let again = GameRecipe::from_stored(fight.to_stored().unwrap()).unwrap();
        assert_eq!(again, fight);
    }

    #[test]
    fn house_rules_are_stored_with_the_recipe_and_build_into_the_setup() {
        let recipe = GameRecipe::normal(3, demo_decks(&["mono-green", "mono-red"]))
            .with_house_rules(with_rules());
        let stored = serde_json::to_value(&recipe).unwrap();
        assert_eq!(
            stored["house_rules"],
            json!({
                "starting_life": 40,
                "opening_hand_size": 5,
                "max_hand_size": "unlimited",
            })
        );
        let back: GameRecipe = serde_json::from_value(stored).unwrap();
        assert_eq!(back, recipe);
        let setup = back.build().unwrap();
        assert_eq!(setup.house_rules, with_rules());
        let state = GameState::from_setup(&setup).unwrap();
        assert!(state.players().iter().all(|p| p.life() == 40));
    }

    #[test]
    fn the_rules_are_part_of_the_game_the_recipe_rebuilds() {
        let hash = |house: HouseRules| {
            let recipe = GameRecipe::normal(3, demo_decks(&["mono-green", "mono-red"]))
                .with_house_rules(house);
            GameState::from_setup(&recipe.build().unwrap())
                .unwrap()
                .state_hash()
        };
        assert_eq!(hash(with_rules()), hash(with_rules()));
        assert_ne!(hash(with_rules()), hash(HouseRules::default()));
    }

    #[test]
    fn rules_out_of_range_do_not_build() {
        let recipe = GameRecipe::normal(3, demo_decks(&["mono-green", "mono-red"]))
            .with_house_rules(HouseRules {
                opening_hand_size: Some(0),
                ..HouseRules::default()
            });
        match recipe.build() {
            Err(RecipeError::Setup(SetupError::HouseRules(error))) => {
                assert_eq!(error.field(), "opening_hand_size");
            }
            other => panic!("expected the rule to be refused, got {other:?}"),
        }
    }

    #[test]
    fn a_stored_rule_the_server_does_not_know_is_refused() {
        let stored = json!({
            "format": "normal",
            "seed": 3,
            "decks": [],
            "house_rules": { "banana": true },
        });
        assert!(serde_json::from_value::<GameRecipe>(stored).is_err());
    }

    #[test]
    fn taking_fingerprints_again_replaces_stale_ones() {
        let mut recipe = fingerprinted(3, &["mono-green", "mono-red"]);
        let fresh = recipe.clone();
        recipe.fingerprints = vec![before_a_power_changed("mono-green"); 2];
        assert!(recipe.build().is_err());
        assert_eq!(recipe.with_fingerprints().unwrap(), fresh);
    }

    #[rstest]
    #[case::first_seat(&[0], 0)]
    #[case::second_seat(&[1], 1)]
    #[case::third_seat(&[2], 2)]
    #[case::the_first_of_two(&[1, 2], 1)]
    #[case::all_of_them(&[0, 1, 2], 0)]
    fn a_deck_that_no_longer_matches_is_refused_naming_its_first_seat(
        #[case] stale: &[usize],
        #[case] reported: usize,
    ) {
        let ids = ["mono-green", "mono-red", "mono-white"];
        let mut recipe = fingerprinted(1, &ids);
        let current = recipe.fingerprints[reported];
        for &seat in stale {
            recipe.fingerprints[seat] = before_a_power_changed(ids[seat]);
        }
        let stored = recipe.fingerprints[reported];
        let deck = format!("demo deck {:?}", ids[reported]);
        let error = recipe.build().unwrap_err();
        assert_eq!(
            error,
            RecipeError::DeckChanged {
                seat: reported,
                deck: deck.clone(),
                stored,
                current
            }
        );
        assert_eq!(
            error.to_string(),
            format!(
                "the deck changed: seat {reported} ({deck}) was {stored} when the game was created and is {current} now"
            )
        );
    }

    #[rstest]
    #[case::too_few(1)]
    #[case::too_many(3)]
    fn fingerprints_that_are_not_one_per_deck_are_refused(#[case] count: usize) {
        let mut recipe = fingerprinted(1, &["mono-green", "mono-red"]);
        recipe.fingerprints.resize(count, recipe.fingerprints[0]);
        assert_eq!(
            recipe.build().unwrap_err(),
            RecipeError::FingerprintCount {
                decks: 2,
                fingerprints: count
            }
        );
    }

    #[test]
    fn an_unknown_deck_is_reported_before_any_fingerprint_is_compared() {
        let mut recipe = fingerprinted(1, &["mono-green", "mono-red"]);
        recipe.decks[1] = DeckRef::Demo {
            id: "mono-purple".into(),
        };
        assert!(matches!(
            recipe.build().unwrap_err(),
            RecipeError::UnknownDeck { seat: 1, .. }
        ));
        assert!(matches!(
            recipe.with_fingerprints().unwrap_err(),
            RecipeError::UnknownDeck { seat: 1, .. }
        ));
    }

    /// Sixty cards named by id: forty `forest` lands, and twenty creatures of one id each.
    fn ids() -> Vec<String> {
        (0..60)
            .map(|i| {
                if i < 40 {
                    "forest".into()
                } else {
                    format!("bear-{i}")
                }
            })
            .collect()
    }

    fn oracle(ids: Vec<String>) -> DeckRef {
        DeckRef::oracle(ids)
    }

    /// The definitions of `ids()`; a creature's power says which of two builds this is.
    fn catalog(power: i32) -> Catalog {
        let mut cards = vec![(
            "forest".to_owned(),
            mtg_cards::vanilla::basic_land(Color::Green),
        )];
        for i in 40..60 {
            let bear =
                mtg_cards::vanilla::creature(&format!("Bear {i}"), 1, &[Color::Green], power, 2);
            cards.push((format!("bear-{i}"), bear));
        }
        Catalog::new(cards)
    }

    fn oracle_recipe(power: i32) -> GameRecipe {
        GameRecipe::normal(8, [oracle(ids()), oracle(ids())])
            .with_fingerprints_from(&catalog(power))
            .unwrap()
    }

    /// A deck of `ids()` whose owner plays the cards of `by_hand` by hand.
    fn by_hand_deck(by_hand: &[&str]) -> DeckRef {
        DeckRef::Oracle {
            cards: ids(),
            commanders: Vec::new(),
            companion: None,
            printings: Vec::new(),
            by_hand: by_hand.iter().map(|id| (*id).to_owned()).collect(),
            attractions: Vec::new(),
            contraptions: Vec::new(),
            stickers: Vec::new(),
            satchel: Vec::new(),
            note: None,
        }
    }

    /// The bear of `bear-40` as its owner plays it by hand: a card the catalog tells apart by name.
    fn manual_bears() -> Vec<(String, Arc<CardDefinition>)> {
        vec![(
            "bear-40".to_owned(),
            Arc::new(CardDefinition::new("Bear 40 by hand")),
        )]
    }

    #[rstest]
    #[case::nothing_by_hand(&[], &[], 0)]
    #[case::one_card_by_hand_in_one_seat(&["bear-40"], &[], 1)]
    #[case::the_same_card_by_hand_in_both_seats(&["bear-40"], &["bear-40"], 1)]
    fn a_seat_plays_every_copy_of_its_cards_by_hand_and_the_other_seat_its_own_choice(
        #[case] first: &[&str],
        #[case] second: &[&str],
        #[case] manual_in_first: usize,
    ) {
        let catalog = catalog(2).with_by_hand(manual_bears());
        let recipe = GameRecipe::normal(8, [by_hand_deck(first), by_hand_deck(second)])
            .with_fingerprints_from(&catalog)
            .unwrap();
        let back: GameRecipe =
            serde_json::from_value(serde_json::to_value(&recipe).unwrap()).unwrap();
        assert_eq!(back, recipe, "the choice survives the stored form");
        let seats = recipe.resolve(&catalog).unwrap();
        let by_hand = |seat: &SeatCards| {
            seat.library
                .iter()
                .filter(|card| card.name == "Bear 40 by hand")
                .count()
        };
        assert_eq!(by_hand(&seats[0]), manual_in_first);
        assert_eq!(by_hand(&seats[1]), second.len());
        assert_eq!(
            seats[0].fingerprint().unwrap() == seats[1].fingerprint().unwrap(),
            first == second
        );
        recipe.build_with(&catalog).unwrap();
        assert_eq!(
            recipe.by_hand_ids(),
            if first.is_empty() && second.is_empty() {
                Vec::<String>::new()
            } else {
                vec!["bear-40".to_owned()]
            }
        );
    }

    #[rstest]
    #[case::the_engines(&[])]
    #[case::played_by_hand(&["bear-40"])]
    fn a_card_earned_in_a_run_is_the_engines_whatever_the_deck_plays_by_hand(
        #[case] manual: &[&str],
    ) {
        let mut deck = by_hand_deck(manual);
        if let DeckRef::Oracle { satchel, .. } = &mut deck {
            satchel.push("bear-40".to_owned());
        }
        let catalog = catalog(2).with_by_hand(manual_bears());
        let seats = GameRecipe::normal(8, [deck]).resolve(&catalog).unwrap();
        let earned = catalog.deck(&["bear-40".to_owned()]).unwrap();
        assert_eq!(seats[0].satchel, earned);
    }

    #[test]
    fn a_card_by_hand_without_its_definition_names_the_card_and_none_stays_out_of_the_stored_form()
    {
        let recipe = GameRecipe::normal(8, [by_hand_deck(&["bear-41"])]);
        assert!(matches!(
            recipe.build_with(&catalog(2).with_by_hand(manual_bears())),
            Err(RecipeError::UnknownCards { seat: 0, ref ids }) if ids == &["bear-41".to_owned()]
        ));
        let plain = serde_json::to_value(GameRecipe::normal(8, [by_hand_deck(&[])])).unwrap();
        assert!(plain["decks"][0].get("by_hand").is_none());
    }

    #[test]
    fn the_stored_shape_of_a_deck_of_oracle_ids_is_stable() {
        let recipe = GameRecipe::normal(5, [oracle(vec!["a".into(), "b".into(), "a".into()])]);
        assert_eq!(
            serde_json::to_value(&recipe).unwrap(),
            json!({
                "format": "normal",
                "seed": 5,
                "decks": [{ "kind": "oracle", "cards": ["a", "b", "a"] }],
            })
        );
        let back: GameRecipe =
            serde_json::from_value(serde_json::to_value(&recipe).unwrap()).unwrap();
        assert_eq!(back, recipe);
    }

    #[test]
    fn the_oracle_ids_of_a_recipe_come_once_each_in_order_and_only_from_oracle_decks() {
        let recipe = GameRecipe::normal(
            1,
            [
                DeckRef::Demo {
                    id: "mono-red".into(),
                },
                oracle(vec!["b".into(), "a".into(), "b".into()]),
                oracle(vec!["c".into(), "a".into()]),
            ],
        );
        assert_eq!(recipe.oracle_ids(), ["b", "a", "c"]);
        assert!(
            fingerprinted(1, &["mono-green"]).oracle_ids().is_empty(),
            "demo decks need no cards"
        );
    }

    #[test]
    fn a_deck_of_oracle_ids_builds_from_a_catalog_and_copies_share_a_definition() {
        let setup = oracle_recipe(2).build_with(&catalog(2)).unwrap();
        assert_eq!(setup.players.len(), 2);
        let library = &setup.players[0].library;
        assert_eq!(library.len(), 60);
        assert!(
            Arc::ptr_eq(&library[0], &library[39]),
            "forty copies of one card"
        );
        assert_eq!(names(library)[40], "Bear 40");
        // The same recipe and catalog make the same game.
        let hash = |setup: &GameSetup| GameState::from_setup(setup).unwrap().state_hash();
        assert_eq!(
            hash(&setup),
            hash(&oracle_recipe(2).build_with(&catalog(2)).unwrap())
        );
    }

    #[test]
    fn without_its_catalog_a_deck_of_oracle_ids_does_not_build() {
        let recipe = oracle_recipe(2);
        assert!(matches!(
            recipe.build().unwrap_err(),
            RecipeError::UnknownCards { seat: 0, .. }
        ));
        assert!(matches!(
            GameRecipe::normal(1, [oracle(ids())])
                .with_fingerprints()
                .unwrap_err(),
            RecipeError::UnknownCards { seat: 0, .. }
        ));
    }

    #[test]
    fn every_missing_card_is_named_once_for_the_first_seat_that_lacks_any() {
        let mut short = catalog(2);
        short.cards.remove("bear-41");
        short.cards.remove("bear-57");
        let recipe = GameRecipe::normal(1, [oracle(vec!["forest".into(); 60]), oracle(ids())]);
        let error = recipe.build_with(&short).unwrap_err();
        assert_eq!(
            error,
            RecipeError::UnknownCards {
                seat: 1,
                ids: vec!["bear-41".into(), "bear-57".into()]
            }
        );
        assert_eq!(
            error.to_string(),
            "seat 1: no card for the oracle id(s) bear-41, bear-57"
        );
        let twice = vec!["ghost".to_owned(); 5];
        let error = GameRecipe::normal(1, [oracle(twice)])
            .build_with(&Catalog::default())
            .unwrap_err();
        assert_eq!(
            error,
            RecipeError::UnknownCards {
                seat: 0,
                ids: vec!["ghost".into()]
            }
        );
    }

    #[test]
    fn a_changed_definition_fails_the_deck_like_a_changed_demo_deck() {
        let recipe = oracle_recipe(2);
        assert!(recipe.is_fingerprinted());
        assert!(recipe.build_with(&catalog(2)).is_ok());
        let error = recipe.build_with(&catalog(3)).unwrap_err();
        match error {
            RecipeError::DeckChanged {
                seat,
                deck,
                stored,
                current,
            } => {
                assert_eq!((seat, deck.as_str()), (0, "deck of 60 cards by oracle id"));
                assert_ne!(stored, current);
                assert_eq!(current, oracle_recipe(3).fingerprints[0]);
            }
            other => panic!("{other}"),
        }
    }

    #[test]
    fn oracle_decks_need_no_fingerprints_to_build_and_do_not_disturb_demo_games() {
        let mut recipe = oracle_recipe(2);
        recipe.fingerprints.clear();
        assert!(
            recipe.build_with(&catalog(9)).is_ok(),
            "unchecked like any recipe without them"
        );
        let plain = fingerprinted(2, &["mono-green", "mono-red"]);
        let setup = plain.build_with(&catalog(2)).unwrap();
        assert_eq!(
            setup.players.len(),
            2,
            "a catalog nobody asked for is ignored"
        );
    }

    #[rstest]
    #[case::no_such_format(json!({"format": "modern", "seed": 1, "decks": []}))]
    #[case::no_such_deck_kind(json!({"format": "normal", "seed": 1, "decks": [{"kind": "list", "cards": []}]}))]
    #[case::negative_seed(json!({"format": "normal", "seed": -1, "decks": []}))]
    #[case::missing_seed(json!({"format": "normal", "decks": []}))]
    #[case::extra_field(json!({"format": "normal", "seed": 1, "decks": [], "banned": []}))]
    #[case::fingerprint_of_another_version(json!({"format": "normal", "seed": 1, "decks": [], "fingerprints": ["v2:7cab379fe30b1810069843fcf113cbbbfa8f11784d9772bdd68b49c77e0c1ceb"]}))]
    #[case::fingerprint_that_is_not_hex(json!({"format": "normal", "seed": 1, "decks": [], "fingerprints": ["v1:green"]}))]
    #[case::fingerprint_that_is_not_text(json!({"format": "normal", "seed": 1, "decks": [], "fingerprints": [7]}))]
    #[case::fingerprints_that_are_not_a_list(json!({"format": "normal", "seed": 1, "decks": [], "fingerprints": "v1:00"}))]
    #[case::null_fingerprints(json!({"format": "normal", "seed": 1, "decks": [], "fingerprints": null}))]
    #[case::not_an_object(json!("normal"))]
    #[case::null(json!(null))]
    fn recipes_that_do_not_decode_are_refused(#[case] stored: serde_json::Value) {
        assert!(serde_json::from_value::<GameRecipe>(stored).is_err());
    }

    #[rstest]
    #[case::unknown_deck(&["mono-green", "mono-purple"], Some(1))]
    #[case::empty_id(&[""], Some(0))]
    #[case::one_seat(&["mono-green"], None)]
    #[case::no_seats(&[], None)]
    fn recipes_that_are_not_playable_are_refused(
        #[case] ids: &[&str],
        #[case] unknown_seat: Option<usize>,
    ) {
        let error = GameRecipe::normal(1, demo_decks(ids)).build().unwrap_err();
        match unknown_seat {
            Some(seat) => assert!(
                matches!(error, RecipeError::UnknownDeck { seat: s, .. } if s == seat),
                "{error}"
            ),
            None => assert!(matches!(error, RecipeError::Setup(_)), "{error}"),
        }
    }

    #[rstest]
    #[case::normal("normal", Some(FormatKind::Normal))]
    #[case::commander("commander", Some(FormatKind::Commander))]
    #[case::unknown("modern", None)]
    #[case::capitals("Commander", None)]
    #[case::empty("", None)]
    fn a_format_is_named_by_its_wire_key(#[case] key: &str, #[case] expected: Option<FormatKind>) {
        assert_eq!(FormatKind::parse(key), expected);
        if let Some(kind) = expected {
            assert_eq!(kind.as_str(), key);
            assert_eq!(kind.rules().name(), key);
            let stored = serde_json::to_value(kind).unwrap();
            assert_eq!(stored, json!(key));
        }
    }

    /// The ids of a Commander library: 60 Forests and 39 bears, each bear once.
    fn library_ids() -> Vec<String> {
        (0..99)
            .map(|i| {
                if i < 60 {
                    "forest".into()
                } else {
                    format!("bear-{i}")
                }
            })
            .collect()
    }

    /// The definitions of `library_ids()` and of the commander `chief`, whose power says which of
    /// two builds this is.
    fn led_catalog(power: i32) -> Catalog {
        let mut cards = vec![(
            "forest".to_owned(),
            mtg_cards::vanilla::basic_land(Color::Green),
        )];
        for i in 60..99 {
            let bear = mtg_cards::vanilla::creature(&format!("Bear {i}"), 1, &[Color::Green], 2, 2);
            cards.push((format!("bear-{i}"), bear));
        }
        let chief = CardDefinition::new("Chief")
            .with_type(mtg_core::card::CardType::Creature)
            .with_supertype(mtg_core::card::Supertype::Legendary)
            .with_mana_cost(mtg_core::mana::ManaCost::parse("{2}{G}").unwrap())
            .with_power_toughness(power, 3);
        cards.push(("chief".to_owned(), Arc::new(chief)));
        Catalog::new(cards)
    }

    fn led(commanders: &[&str]) -> DeckRef {
        DeckRef::Oracle {
            cards: library_ids(),
            commanders: commanders.iter().map(|id| (*id).to_owned()).collect(),
            companion: None,
            printings: Vec::new(),
            by_hand: Vec::new(),
            attractions: Vec::new(),
            contraptions: Vec::new(),
            stickers: Vec::new(),
            satchel: Vec::new(),
            note: None,
        }
    }

    fn commander_recipe(seats: usize, power: i32) -> GameRecipe {
        GameRecipe::commander(11, vec![led(&["chief"]); seats])
            .with_fingerprints_from(&led_catalog(power))
            .unwrap()
    }

    #[rstest]
    #[case::two(2)]
    #[case::three(3)]
    #[case::four(4)]
    #[case::six(6)]
    #[case::eight(8)]
    #[case::twelve(12)]
    #[case::thirteen(13)]
    #[case::twenty_four(24)]
    #[case::sixty_four(64)]
    fn a_commander_recipe_rebuilds_the_game_with_each_seats_commander_in_its_command_zone(
        #[case] seats: usize,
    ) {
        let recipe = commander_recipe(seats, 3);
        assert_eq!(recipe.fingerprints.len(), seats);
        let back: GameRecipe =
            serde_json::from_str(&serde_json::to_string(&recipe).unwrap()).unwrap();
        assert_eq!(back, recipe);

        let (first, second) = (
            recipe.build_with(&led_catalog(3)).unwrap(),
            back.build_with(&led_catalog(3)).unwrap(),
        );
        assert_eq!(first.format.name(), "commander");
        assert_eq!(first.players.len(), seats);
        for player in &first.players {
            assert_eq!(player.library.len(), 99);
            assert_eq!(player.commanders.len(), 1);
            assert_eq!(player.commanders[0].name, "Chief");
        }
        let hash = |setup: &GameSetup| GameState::from_setup(setup).unwrap().state_hash();
        assert_eq!(hash(&first), hash(&second));
    }

    #[test]
    fn the_stored_shape_of_a_commander_recipe_names_the_commanders_beside_the_library() {
        let recipe = GameRecipe::commander(5, [led(&["chief"]), led(&["a", "b"])]);
        let stored = serde_json::to_value(&recipe).unwrap();
        assert_eq!(stored["format"], "commander");
        assert_eq!(stored["decks"][0]["kind"], "oracle");
        assert_eq!(stored["decks"][0]["commanders"], json!(["chief"]));
        assert_eq!(stored["decks"][1]["commanders"], json!(["a", "b"]));
        assert_eq!(
            stored["decks"][0]["cards"].as_array().map(Vec::len),
            Some(99)
        );
        let back: GameRecipe = serde_json::from_value(stored).unwrap();
        assert_eq!(back, recipe);
        // A deck without commanders keeps the shape it had before the format existed.
        let plain =
            serde_json::to_value(GameRecipe::normal(5, [oracle(vec!["a".into()])])).unwrap();
        assert!(plain["decks"][0].get("commanders").is_none());
    }

    #[test]
    fn the_oracle_ids_of_a_commander_recipe_include_the_commanders() {
        let recipe = GameRecipe::commander(1, [led(&["chief"]), led(&["chief", "other"])]);
        let ids = recipe.oracle_ids();
        assert_eq!(ids.first().map(String::as_str), Some("forest"));
        assert_eq!(&ids[ids.len() - 2..], ["chief", "other"]);
        assert_eq!(ids.len(), 1 + 39 + 2, "forest, 39 bears, two commanders");
    }

    fn strings(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    fn art(cards: &[(&str, Option<&str>)]) -> Vec<CardArt> {
        cards
            .iter()
            .map(|(oracle_id, printing)| CardArt {
                oracle_id: (*oracle_id).to_owned(),
                printing: printing.map(str::to_owned),
            })
            .collect()
    }

    #[rstest]
    #[case::copies_of_one_printing_count_once(
        &["a", "a", "b"], &[], None, &[Some("p"), Some("p"), None],
        &[("a", Some("p")), ("b", None)],
    )]
    #[case::printings_of_one_card_count_apart(
        &["a", "a"], &[], None, &[Some("p"), Some("q")],
        &[("a", Some("p")), ("a", Some("q"))],
    )]
    #[case::a_line_without_a_printing_is_the_card_alone(
        &["a", "a"], &[], None, &[Some("p"), None],
        &[("a", Some("p")), ("a", None)],
    )]
    #[case::a_short_list_leaves_the_rest_bare(
        &["a", "b", "c"], &[], None, &[Some("p")],
        &[("a", Some("p")), ("b", None), ("c", None)],
    )]
    #[case::no_list_is_all_bare(
        &["a", "b", "a"], &[], None, &[],
        &[("a", None), ("b", None)],
    )]
    #[case::commanders_and_the_companion_follow_the_cards(
        &["a"], &["k", "l"], Some("z"), &[Some("p"), Some("q"), None, Some("r")],
        &[("a", Some("p")), ("k", Some("q")), ("l", None), ("z", Some("r"))],
    )]
    fn the_card_art_of_a_deck_names_each_card_and_chosen_printing_once(
        #[case] cards: &[&str],
        #[case] commanders: &[&str],
        #[case] companion: Option<&str>,
        #[case] printings: &[Option<&str>],
        #[case] expected: &[(&str, Option<&str>)],
    ) {
        let deck = DeckRef::Oracle {
            cards: strings(cards),
            commanders: strings(commanders),
            companion: companion.map(str::to_owned),
            printings: printings.iter().map(|id| id.map(str::to_owned)).collect(),
            by_hand: Vec::new(),
            attractions: Vec::new(),
            contraptions: Vec::new(),
            stickers: Vec::new(),
            satchel: Vec::new(),
            note: None,
        };
        let recipe = GameRecipe::normal(1, [deck.clone(), deck]);
        assert_eq!(recipe.card_art(), art(expected));
    }

    #[test]
    fn the_card_art_of_a_table_joins_the_seats_and_leaves_demo_decks_out() {
        let printed = |cards: &[&str], printings: &[Option<&str>]| DeckRef::Oracle {
            cards: strings(cards),
            commanders: Vec::new(),
            companion: None,
            printings: printings.iter().map(|id| id.map(str::to_owned)).collect(),
            by_hand: Vec::new(),
            attractions: Vec::new(),
            contraptions: Vec::new(),
            stickers: Vec::new(),
            satchel: Vec::new(),
            note: None,
        };
        let recipe = GameRecipe::normal(
            1,
            [
                printed(&["b", "a"], &[Some("p")]),
                DeckRef::Demo {
                    id: "mono-red".into(),
                },
                printed(&["a", "c"], &[Some("q"), None]),
            ],
        );
        assert_eq!(
            recipe.card_art(),
            art(&[("b", Some("p")), ("a", None), ("a", Some("q")), ("c", None)])
        );
        assert_eq!(fingerprinted(1, &["mono-green"]).card_art(), art(&[]));
    }

    #[test]
    fn a_changed_commander_fails_the_resume_like_a_changed_library_card() {
        let recipe = commander_recipe(2, 3);
        match recipe.build_with(&led_catalog(4)).unwrap_err() {
            RecipeError::DeckChanged { seat, deck, .. } => {
                assert_eq!(seat, 0);
                assert!(deck.contains("1 commander"), "{deck}");
            }
            other => panic!("{other}"),
        }
        assert!(recipe.build_with(&led_catalog(3)).is_ok());
    }

    #[test]
    fn a_commander_the_catalog_lacks_is_named_with_the_cards_it_lacks() {
        let recipe = GameRecipe::commander(1, [led(&["chief"]), led(&["chief"])]);
        let error = recipe.build_with(&Catalog::default()).unwrap_err();
        match error {
            RecipeError::UnknownCards { seat, ids } => {
                assert_eq!(seat, 0);
                assert!(ids.contains(&"chief".to_owned()) && ids.contains(&"forest".to_owned()));
            }
            other => panic!("{other}"),
        }
    }

    #[rstest]
    #[case::two(2)]
    #[case::three(3)]
    #[case::four(4)]
    #[case::six(6)]
    #[case::twelve(12)]
    #[case::twenty_four(24)]
    #[case::sixty_four(64)]
    fn seats_without_a_deck_hold_a_stand_in_the_format_accepts(#[case] seats: usize) {
        let stand_in = DeckRef::Demo {
            id: demo::COMMANDER_STAND_IN.into(),
        };
        let recipe = GameRecipe::commander(1, vec![stand_in.clone(); seats])
            .with_fingerprints()
            .unwrap();
        let setup = recipe.build().unwrap();
        assert!(
            setup
                .players
                .iter()
                .all(|p| p.commanders.len() == 1 && p.library.len() == 99)
        );
        // Only the Commander format has a command zone for it.
        let normal = GameRecipe::normal(1, vec![stand_in; seats]);
        assert!(matches!(normal.build().unwrap_err(), RecipeError::Setup(_)));
    }

    #[rstest]
    #[case::the_formats(100, "commander-stand-in")]
    #[case::the_least(40, "commander-stand-in-40")]
    #[case::fifty_one(51, "commander-stand-in-51")]
    #[case::the_most(250, "commander-stand-in-250")]
    fn a_stand_in_holds_the_deck_size_of_its_table(#[case] size: usize, #[case] id: &str) {
        assert_eq!(demo::commander_stand_in_id(size), id);
        assert_eq!(demo::commander_stand_in_size(id), Some(size));
        let rules = HouseRules {
            deck: mtg_core::house::DeckRules {
                deck_size: u32::try_from(size).ok(),
                ..Default::default()
            },
            ..HouseRules::default()
        };
        let stand_in = DeckRef::Demo { id: id.into() };
        let recipe = GameRecipe::commander(1, vec![stand_in; 3])
            .with_house_rules(rules)
            .with_fingerprints()
            .unwrap();
        let setup = recipe.build().unwrap();
        assert!(setup.players.iter().all(|p| p.library.len() == size - 1));
    }

    #[rstest]
    #[case::other_deck("mono-red")]
    #[case::no_size("commander-stand-in-")]
    #[case::not_a_number("commander-stand-in-many")]
    #[case::below_every_table("commander-stand-in-39")]
    #[case::above_every_table("commander-stand-in-251")]
    #[case::negative("commander-stand-in--5")]
    fn only_a_size_a_table_can_set_names_a_stand_in(#[case] id: &str) {
        assert_eq!(demo::commander_stand_in_size(id), None);
    }

    #[test]
    fn a_recipe_stored_before_commanders_existed_reads_with_none() {
        let stored = json!({
            "format": "normal",
            "seed": 4,
            "decks": [{ "kind": "oracle", "cards": ["a", "b"] }],
        });
        let recipe: GameRecipe = serde_json::from_value(stored.clone()).unwrap();
        assert_eq!(
            recipe.decks,
            [DeckRef::oracle(vec!["a".into(), "b".into()])]
        );
        assert_eq!(serde_json::to_value(&recipe).unwrap(), stored);
    }

    #[test]
    fn a_commander_fingerprint_depends_on_the_commanders_and_a_plain_one_does_not() {
        let catalog = led_catalog(3);
        let library = catalog.deck(&library_ids()).unwrap();
        let chief = catalog.deck(&["chief".to_owned()]).unwrap();
        let plain = DeckFingerprint::of(&library).unwrap();
        assert_eq!(DeckFingerprint::of_seat(&library, &[]).unwrap(), plain);
        let led = DeckFingerprint::of_seat(&library, &chief).unwrap();
        assert_ne!(led, plain);
        // The same cards as library cards are another deck than as commanders.
        let moved: Vec<_> = library.iter().chain(&chief).cloned().collect();
        assert_ne!(DeckFingerprint::of(&moved).unwrap(), led);
        assert_ne!(
            DeckFingerprint::of_seat(
                &library,
                &led_catalog(4).deck(&["chief".to_owned()]).unwrap()
            )
            .unwrap(),
            led
        );
    }
}
