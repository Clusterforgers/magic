//! The decks the seats of a lobby play.
//!
//! A [`ChosenDeck`] is a snapshot taken when a deck is chosen: the cards the engine is given, the
//! recipe's name for them (a built-in deck's id, or the oracle id of every card) with their
//! fingerprint, and the three facts the table is told of it. Editing or deleting the stored deck
//! afterwards changes nothing. [`SeatDecks`] keeps one choice per seat while the game is in its
//! lobby; the decks of the seats go into the game's recipe when it starts.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::deck::Issue;
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::Teams;
use mtg_engine::Event;
use mtg_engine::un33_attractions::AttractionCard;
use mtg_protocol::SeatDeck;

use crate::cards::{canonical, reprinted, with_printings};
use crate::deck_choice::format_issues;
use crate::demo::{self, DemoDeck};
use crate::recipe::{
    AttractionRef, Catalog, DeckFingerprint, DeckNote, DeckRef, FingerprintError, FormatKind,
    GameRecipe, RecipeError, SeatCards, merged_reads,
};

/// The format key the table is told for a built-in deck.
const DEMO_FORMAT: &str = "normal";

/// The name a lobby that came back after a restart tells for a deck whose recipe kept none.
const RESTORED_NAME: &str = "Deck";

/// A deck chosen for a seat, as it was when it was chosen.
#[derive(Debug, Clone)]
pub struct ChosenDeck {
    cards: Arc<[Arc<CardDefinition>]>,
    commanders: Arc<[Arc<CardDefinition>]>,
    companion: Option<Arc<CardDefinition>>,
    attractions: Arc<[AttractionCard]>,
    contraptions: Arc<[Arc<CardDefinition>]>,
    stickers: Arc<[Arc<CardDefinition>]>,
    satchel: Arc<[Arc<CardDefinition>]>,
    deck: DeckRef,
    fingerprint: DeckFingerprint,
    note: SeatDeck,
    own_issues: Arc<[Issue]>,
    reads: BTreeMap<String, String>,
    conjured: BTreeMap<String, Arc<CardDefinition>>,
    /// The real name of a deck drawn at random, which the table hears only at the start; `None` for a deck chosen by name.
    hidden: Option<String>,
    /// Whether the list is public: an unchanged precon, whose list anyone can read.
    public: bool,
}

impl ChosenDeck {
    /// A built-in deck. Every card is one the engine fully supports, so the table has nothing to resolve by hand.
    pub fn demo(deck: &DemoDeck) -> Result<ChosenDeck, FingerprintError> {
        let cards = deck.cards();
        Ok(ChosenDeck {
            fingerprint: DeckFingerprint::of(&cards)?,
            cards: cards.into(),
            commanders: Arc::from([]),
            companion: None,
            attractions: Arc::from([]),
            contraptions: Arc::from([]),
            stickers: Arc::from([]),
            satchel: Arc::from([]),
            deck: DeckRef::Demo {
                id: deck.id.to_owned(),
            },
            note: SeatDeck {
                name: deck.name.to_owned(),
                format: DEMO_FORMAT.to_owned(),
                manual_cards: 0,
                warnings: 0,
            },
            own_issues: Arc::from([]),
            reads: BTreeMap::new(),
            conjured: BTreeMap::new(),
            hidden: None,
            public: false,
        })
    }

    /// What the recipe of a `format` table under `house` names for a seat without a deck: a built-in deck, or for
    /// Commander a stand-in of the table's deck size.
    pub fn stand_in(
        format: FormatKind,
        house: &HouseRules,
    ) -> Result<ChosenDeck, FingerprintError> {
        match format {
            FormatKind::Normal => ChosenDeck::demo(demo::stand_in()),
            FormatKind::Commander => ChosenDeck::commander_stand_in_of(
                house
                    .deck
                    .deck_size
                    .map_or(demo::COMMANDER_DECK, |size| size as usize),
            ),
        }
    }

    /// What a Commander seat holds until its holder chooses a deck; the seat cannot be ready with it.
    pub fn commander_stand_in() -> Result<ChosenDeck, FingerprintError> {
        ChosenDeck::commander_stand_in_of(demo::COMMANDER_DECK)
    }

    /// Like [`ChosenDeck::commander_stand_in`], for a table whose decks hold `size` cards, the
    /// commander included, so the stand-in passes the table's own deck check.
    pub fn commander_stand_in_of(size: usize) -> Result<ChosenDeck, FingerprintError> {
        let (commander, library) = demo::commander_stand_in_of(size);
        Ok(ChosenDeck {
            fingerprint: DeckFingerprint::of_seat(&library, std::slice::from_ref(&commander))?,
            cards: library.into(),
            commanders: Arc::from([commander]),
            companion: None,
            attractions: Arc::from([]),
            contraptions: Arc::from([]),
            stickers: Arc::from([]),
            satchel: Arc::from([]),
            deck: DeckRef::Demo {
                id: demo::commander_stand_in_id(size),
            },
            note: SeatDeck {
                name: "No deck".to_owned(),
                format: "commander".to_owned(),
                manual_cards: 0,
                warnings: 0,
            },
            own_issues: Arc::from([]),
            reads: BTreeMap::new(),
            conjured: BTreeMap::new(),
            hidden: None,
            public: false,
        })
    }

    /// A stored deck as assembled: `oracle_ids` names every card of the library in deck order and
    /// `cards` holds their definitions in the same order. `note` is what the table is told.
    pub fn stored(
        oracle_ids: Vec<String>,
        cards: Vec<Arc<CardDefinition>>,
        note: SeatDeck,
    ) -> Result<ChosenDeck, FingerprintError> {
        ChosenDeck::led(oracle_ids, cards, Vec::new(), Vec::new(), note)
    }

    /// Like [`ChosenDeck::stored`], for a deck led by commanders: `commander_ids` names them and
    /// `commanders` holds their definitions in the same order. The seat starts with them in its
    /// command zone, and they are part of the deck's fingerprint.
    pub fn led(
        oracle_ids: Vec<String>,
        cards: Vec<Arc<CardDefinition>>,
        commander_ids: Vec<String>,
        commanders: Vec<Arc<CardDefinition>>,
        note: SeatDeck,
    ) -> Result<ChosenDeck, FingerprintError> {
        Ok(ChosenDeck {
            fingerprint: DeckFingerprint::of_seat(&cards, &commanders)?,
            cards: cards.into(),
            commanders: commanders.into(),
            companion: None,
            attractions: Arc::from([]),
            contraptions: Arc::from([]),
            stickers: Arc::from([]),
            satchel: Arc::from([]),
            deck: DeckRef::Oracle {
                cards: oracle_ids,
                commanders: commander_ids,
                companion: None,
                printings: Vec::new(),
                by_hand: Vec::new(),
                attractions: Vec::new(),
                contraptions: Vec::new(),
                stickers: Vec::new(),
                satchel: Vec::new(),
                note: None,
            },
            note,
            own_issues: Arc::from([]),
            reads: BTreeMap::new(),
            conjured: BTreeMap::new(),
            hidden: None,
            public: false,
        })
    }

    /// The deck with `cards` (each an oracle id and its card) as its Delves Satchel: the cards a hero earned in the run,
    /// castable from the command zone while the library stays as it is. They are part of the deck's fingerprint and the
    /// recipe keeps them; a built-in deck has no oracle ids to name them by and stays as it is.
    pub fn with_satchel(
        mut self,
        cards: &[(String, Arc<CardDefinition>)],
    ) -> Result<ChosenDeck, FingerprintError> {
        if cards.is_empty() {
            return Ok(self);
        }
        // A precon with earned cards is no list anyone can read.
        self.public = false;
        if let DeckRef::Oracle { satchel, .. } = &mut self.deck {
            *satchel = cards
                .iter()
                .map(|(oracle_id, _)| oracle_id.clone())
                .collect();
            self.satchel = cards.iter().map(|(_, card)| Arc::clone(card)).collect();
            self.fingerprint = self.of_every_zone()?;
        }
        Ok(self)
    }

    /// The deck less one library copy of each card named in `names`: the cards a Delves hero gave up for an event's
    /// cost. The recipe and the fingerprint follow; a built-in deck has no oracle ids to name them by and stays as it is.
    pub fn without(mut self, names: &[String]) -> Result<ChosenDeck, FingerprintError> {
        // A precon less some cards is no list anyone can read.
        self.public &= names.is_empty();
        let DeckRef::Oracle {
            cards: ids,
            printings,
            ..
        } = &mut self.deck
        else {
            return Ok(self);
        };
        let mut left: Vec<&str> = names.iter().map(String::as_str).collect();
        let keep: Vec<bool> = self
            .cards
            .iter()
            .map(
                |card| match left.iter().position(|name| *name == card.name) {
                    Some(at) => {
                        left.swap_remove(at);
                        false
                    }
                    None => true,
                },
            )
            .collect();
        if keep.iter().all(|kept| *kept) {
            return Ok(self);
        }
        let kept = |at: usize| keep.get(at).copied().unwrap_or(true);
        self.cards = self
            .cards
            .iter()
            .enumerate()
            .filter(|(at, _)| kept(*at))
            .map(|(_, card)| Arc::clone(card))
            .collect();
        *ids = std::mem::take(ids)
            .into_iter()
            .enumerate()
            .filter(|(at, _)| kept(*at))
            .map(|(_, id)| id)
            .collect();
        *printings = std::mem::take(printings)
            .into_iter()
            .enumerate()
            .filter(|(at, _)| kept(*at))
            .map(|(_, printing)| printing)
            .collect();
        self.fingerprint = self.of_every_zone()?;
        Ok(self)
    }

    /// The cards of the deck's Delves Satchel; empty outside a Delves fight.
    pub fn satchel(&self) -> &[Arc<CardDefinition>] {
        &self.satchel
    }

    /// The deck with the printing each deck line chose: one entry for every card of the library, then of the
    /// commanders, then the companion, `None` for a card whose line named none. The cards carry it in their identity
    /// and the recipe keeps it for a resumed game; the fingerprint is the same. A built-in deck has no printings and
    /// stays as it is.
    #[must_use]
    pub fn with_printings(mut self, printings: Vec<Option<String>>) -> ChosenDeck {
        let DeckRef::Oracle {
            printings: kept, ..
        } = &mut self.deck
        else {
            return self;
        };
        if printings.iter().all(Option::is_none) {
            return self;
        }
        let (library, leaders) = (self.cards.len(), self.commanders.len());
        let all: Vec<Arc<CardDefinition>> = self
            .cards
            .iter()
            .chain(self.commanders.iter())
            .chain(self.companion.iter())
            .cloned()
            .collect();
        let mut printed = with_printings(&all, &printings);
        self.companion = printed.split_off(library + leaders).pop();
        self.commanders = printed.split_off(library).into();
        self.cards = printed.into();
        *kept = printings;
        self
    }

    /// The deck noting the oracle ids of the cards its owner plays by hand, so a resumed game hosts them alike; the
    /// cards are already the definitions played by hand. A built-in deck has none and stays as it is.
    #[must_use]
    pub fn with_by_hand(mut self, ids: Vec<String>) -> ChosenDeck {
        if let DeckRef::Oracle { by_hand, .. } = &mut self.deck {
            *by_hand = ids;
        }
        self
    }

    /// The deck with `card` (its oracle id is `oracle_id`) as the seat's companion (CR 702.139): the
    /// game keeps it outside the game, and it is part of the deck's fingerprint. A built-in deck has
    /// no oracle ids to name it by and stays as it is.
    pub fn with_companion(
        mut self,
        oracle_id: String,
        card: Arc<CardDefinition>,
    ) -> Result<ChosenDeck, FingerprintError> {
        if let DeckRef::Oracle { companion, .. } = &mut self.deck {
            *companion = Some(oracle_id);
            self.companion = Some(card);
            self.fingerprint = self.of_every_zone()?;
        }
        Ok(self)
    }

    /// What the table is told of the deck.
    pub fn note(&self) -> &SeatDeck {
        &self.note
    }

    /// The deck under `label` until the start, for a deck drawn at random: the table, its holder included, sees the
    /// label in the lobby and the real name when the game starts ([`ChosenDeck::revealed`]).
    #[must_use]
    pub fn hidden_as(mut self, label: &str) -> ChosenDeck {
        let name = std::mem::replace(&mut self.note.name, label.to_owned());
        self.hidden = Some(name);
        self
    }

    /// The deck under its own name, once the table knows it.
    #[must_use]
    fn shown(mut self) -> ChosenDeck {
        if let Some(name) = self.hidden.take() {
            self.note.name = name;
        }
        self
    }

    /// The deck as a list anyone can read: an unchanged precon.
    #[must_use]
    pub fn public_list(mut self) -> ChosenDeck {
        self.public = true;
        self
    }

    /// Whether the list is public (an unchanged precon), so every viewer may look through it.
    pub fn is_public(&self) -> bool {
        self.public
    }

    /// The real name of a deck drawn at random, told at the start; `None` for a deck chosen by name.
    pub fn revealed(&self) -> Option<&str> {
        self.hidden.as_deref()
    }

    /// How the recipe names the deck.
    pub fn reference(&self) -> &DeckRef {
        &self.deck
    }

    /// The deck as a recipe stores it: its name for the cards with, for a deck of oracle ids, what the table is told
    /// of it, so a lobby that comes back after a restart tells the same ([`ChosenDeck::restored`]).
    pub fn recorded(&self) -> DeckRef {
        let mut deck = self.deck.clone();
        if let DeckRef::Oracle { note, .. } = &mut deck {
            *note = Some(Box::new(DeckNote {
                name: self.note.name.clone(),
                format: self.note.format.clone(),
                manual_cards: self.note.manual_cards,
                warnings: self.note.warnings,
                hidden: self.hidden.clone(),
                public: self.public,
            }));
        }
        deck
    }

    /// The deck of oracle ids `deck` that a stored recipe of `format` names, from its `cards` as the recipe builds
    /// them: the table is told what the recipe kept of it, and its cards play on `reads` and may conjure `conjured`,
    /// the game's own. The issues of its own check are gone; the warnings the table was told stay.
    pub(crate) fn restored(
        deck: &DeckRef,
        cards: SeatCards,
        format: FormatKind,
        reads: BTreeMap<String, String>,
        conjured: BTreeMap<String, Arc<CardDefinition>>,
    ) -> Result<ChosenDeck, FingerprintError> {
        let fingerprint = cards.fingerprint()?;
        let mut deck = deck.clone();
        let kept = match &mut deck {
            DeckRef::Oracle { note, .. } => note.take().map(|kept| *kept),
            DeckRef::Demo { .. } => None,
        };
        let public = kept.as_ref().is_some_and(|kept| kept.public);
        let (note, hidden) = match kept {
            Some(kept) => (
                SeatDeck {
                    name: kept.name,
                    format: kept.format,
                    manual_cards: kept.manual_cards,
                    warnings: kept.warnings,
                },
                kept.hidden,
            ),
            // A recipe stored before the note keeps no name for the deck.
            None => (
                SeatDeck {
                    name: RESTORED_NAME.to_owned(),
                    format: format.as_str().to_owned(),
                    manual_cards: 0,
                    warnings: 0,
                },
                None,
            ),
        };
        Ok(ChosenDeck {
            cards: cards.library.into(),
            commanders: cards.commanders.into(),
            companion: cards.companion,
            attractions: cards.attractions.into(),
            contraptions: cards.contraptions.into(),
            stickers: cards.stickers.into(),
            satchel: cards.satchel.into(),
            deck,
            fingerprint,
            note,
            own_issues: Arc::from([]),
            reads,
            conjured,
            hidden,
            public,
        })
    }

    /// The fingerprint of the cards the engine is given.
    pub fn fingerprint(&self) -> &DeckFingerprint {
        &self.fingerprint
    }

    /// The library, in deck order.
    pub fn cards(&self) -> &[Arc<CardDefinition>] {
        &self.cards
    }

    /// The commanders the seat starts with in its command zone; none outside Commander.
    pub fn commanders(&self) -> &[Arc<CardDefinition>] {
        &self.commanders
    }

    /// The companion the seat names, a card the game keeps outside it until the seat pays for it.
    pub fn companion(&self) -> Option<&Arc<CardDefinition>> {
        self.companion.as_ref()
    }

    /// The seat's Attraction deck (CR 717.2), top card first; empty for a deck without one.
    pub fn attractions(&self) -> &[AttractionCard] {
        &self.attractions
    }

    /// The deck with this Attraction deck: each card's oracle id, definition and lights. It is part of the deck's
    /// fingerprint and the recipe keeps it; a built-in deck has no oracle ids to name it by and stays as it is.
    pub fn with_attractions(
        mut self,
        cards: Vec<(String, AttractionCard)>,
    ) -> Result<ChosenDeck, FingerprintError> {
        if cards.is_empty() {
            return Ok(self);
        }
        if let DeckRef::Oracle { attractions, .. } = &mut self.deck {
            *attractions = cards
                .iter()
                .map(|(oracle_id, card)| AttractionRef {
                    oracle_id: oracle_id.clone(),
                    lights: card.lights.numbers(),
                })
                .collect();
            self.attractions = cards.into_iter().map(|(_, card)| card).collect();
            self.fingerprint = self.of_every_zone()?;
        }
        Ok(self)
    }

    /// The seat's Contraption deck (Unstable), top card first; empty for a deck without one.
    pub fn contraptions(&self) -> &[Arc<CardDefinition>] {
        &self.contraptions
    }

    /// The deck with this Contraption deck: each card's oracle id and definition. It is part of the deck's
    /// fingerprint and the recipe keeps it; a built-in deck has no oracle ids to name it by and stays as it is.
    pub fn with_contraptions(
        mut self,
        cards: Vec<(String, Arc<CardDefinition>)>,
    ) -> Result<ChosenDeck, FingerprintError> {
        if cards.is_empty() {
            return Ok(self);
        }
        if let DeckRef::Oracle { contraptions, .. } = &mut self.deck {
            *contraptions = cards
                .iter()
                .map(|(oracle_id, _)| oracle_id.clone())
                .collect();
            self.contraptions = cards.into_iter().map(|(_, card)| card).collect();
            self.fingerprint = self.of_every_zone()?;
        }
        Ok(self)
    }

    /// The seat's sticker sheets (CR 123); empty for a deck without any.
    pub fn stickers(&self) -> &[Arc<CardDefinition>] {
        &self.stickers
    }

    /// The deck with these sticker sheets: each sheet's oracle id and definition. They are part of the deck's
    /// fingerprint and the recipe keeps them; a built-in deck has no oracle ids to name them by and stays as it is.
    pub fn with_stickers(
        mut self,
        sheets: Vec<(String, Arc<CardDefinition>)>,
    ) -> Result<ChosenDeck, FingerprintError> {
        if sheets.is_empty() {
            return Ok(self);
        }
        if let DeckRef::Oracle { stickers, .. } = &mut self.deck {
            *stickers = sheets
                .iter()
                .map(|(oracle_id, _)| oracle_id.clone())
                .collect();
            self.stickers = sheets.into_iter().map(|(_, sheet)| sheet).collect();
            self.fingerprint = self.of_every_zone()?;
        }
        Ok(self)
    }

    /// The deck with the drafts its cards play on pinned: the `read_hash` of each card that runs on a read, by oracle id
    /// (the recipe keeps them so a resumed game builds the same cards).
    #[must_use]
    pub fn with_reads(mut self, reads: BTreeMap<String, String>) -> ChosenDeck {
        self.reads = reads;
        self
    }

    /// The deck with these drafts pinned beside those it has, for the cards of its Satchel.
    #[must_use]
    pub(crate) fn with_more_reads(mut self, reads: BTreeMap<String, String>) -> ChosenDeck {
        self.reads.extend(reads);
        self
    }

    /// The deck with the cards its cards can conjure, by the name a conjure asks for.
    #[must_use]
    pub fn with_conjured(mut self, conjured: BTreeMap<String, Arc<CardDefinition>>) -> ChosenDeck {
        self.conjured = conjured;
        self
    }

    /// The cards the deck's cards can conjure, by name.
    pub fn conjured(&self) -> &BTreeMap<String, Arc<CardDefinition>> {
        &self.conjured
    }

    /// The drafts the deck's cards play on, by oracle id.
    pub fn reads(&self) -> &BTreeMap<String, String> {
        &self.reads
    }

    /// Every card definition of the deck, whatever zone the seat starts with it in.
    fn definitions(&self) -> impl Iterator<Item = &Arc<CardDefinition>> {
        self.cards
            .iter()
            .chain(self.commanders.iter())
            .chain(self.companion.iter())
            .chain(self.contraptions.iter())
            .chain(self.stickers.iter())
            .chain(self.satchel.iter())
            .chain(self.attractions.iter().map(|attraction| &attraction.card))
    }

    /// The fingerprint of the cards the deck holds now, as the recipe's rebuild takes it.
    fn of_every_zone(&self) -> Result<DeckFingerprint, FingerprintError> {
        DeckFingerprint::of_seat_all(
            &self.cards,
            &self.commanders,
            self.companion.as_ref(),
            &self.attractions,
            &self.contraptions,
            &self.stickers,
            &self.satchel,
        )
    }

    /// The deck with each card of `chosen` it plays neither on that draft nor by hand rebuilt from the chosen definition
    /// (keeping the deck line's printing) and pinned to it; the fingerprint follows.
    fn adopt(
        &mut self,
        chosen: &BTreeMap<String, (String, Arc<CardDefinition>)>,
    ) -> Result<(), FingerprintError> {
        let mut made: BTreeMap<(String, Option<String>), Arc<CardDefinition>> = BTreeMap::new();
        let mut pinned = BTreeMap::new();
        let by_hand: BTreeSet<String> = match &self.deck {
            DeckRef::Oracle { by_hand, .. } => by_hand.iter().map(|id| canonical(id)).collect(),
            DeckRef::Demo { .. } => BTreeSet::new(),
        };
        let mut swap = |card: &Arc<CardDefinition>, own: bool| -> Arc<CardDefinition> {
            let Some(id) = oracle_of(card) else {
                return Arc::clone(card);
            };
            let Some((hash, source)) = chosen.get(&id) else {
                return Arc::clone(card);
            };
            // What its owner plays by hand is no other seat's to change.
            if self.reads.get(&id) == Some(hash) || (own && by_hand.contains(&id)) {
                return Arc::clone(card);
            }
            pinned.insert(id.clone(), hash.clone());
            let printing = card
                .identity
                .as_ref()
                .and_then(|identity| identity.printing_id.clone());
            let key = (id, printing);
            let built = made.entry(key).or_insert_with_key(|(_, printing)| {
                Arc::new(reprinted(source, printing.as_deref()))
            });
            Arc::clone(built)
        };
        let cards: Vec<_> = self.cards.iter().map(|card| swap(card, true)).collect();
        let commanders: Vec<_> = self
            .commanders
            .iter()
            .map(|card| swap(card, true))
            .collect();
        let companion = self.companion.as_ref().map(|card| swap(card, true));
        let contraptions: Vec<_> = self
            .contraptions
            .iter()
            .map(|card| swap(card, true))
            .collect();
        let stickers: Vec<_> = self.stickers.iter().map(|card| swap(card, true)).collect();
        // A card earned in a Delves run always plays by its rules, as the recipe rebuilds it.
        let satchel: Vec<_> = self.satchel.iter().map(|card| swap(card, false)).collect();
        let attractions: Vec<_> = self
            .attractions
            .iter()
            .map(|attraction| AttractionCard {
                card: swap(&attraction.card, true),
                ..attraction.clone()
            })
            .collect();
        if pinned.is_empty() {
            return Ok(());
        }
        self.cards = cards.into();
        self.commanders = commanders.into();
        self.companion = companion;
        self.contraptions = contraptions.into();
        self.stickers = stickers.into();
        self.satchel = satchel.into();
        self.attractions = attractions.into();
        self.fingerprint = self.of_every_zone()?;
        self.reads.extend(pinned);
        Ok(())
    }

    /// The deck with the issues its own check found (`deck_report` in the deck's format), which a
    /// table's deck rules may lift ([`ChosenDeck::issues_in`]). They are warnings: none refuses the deck.
    #[must_use]
    pub(crate) fn with_own_issues(mut self, issues: Vec<Issue>) -> ChosenDeck {
        self.own_issues = issues.into();
        self
    }

    /// The deck as a table of `format` under `house` rules plays it, and the rules it breaks there
    /// ([`ChosenDeck::issues_in`]): the table is told their count as warnings, and a table without a command zone
    /// takes the commanders into the library (after its cards, so the printings keep their order). Legality never
    /// refuses a deck.
    pub fn for_table(mut self, format: FormatKind, house: &HouseRules) -> (ChosenDeck, Vec<Issue>) {
        let issues = self.issues_in(format, house);
        self.note.warnings = u32::try_from(issues.len()).unwrap_or(u32::MAX);
        let oracle = matches!(self.deck, DeckRef::Oracle { .. });
        if format == FormatKind::Normal && oracle && !self.commanders.is_empty() {
            let cards: Vec<Arc<CardDefinition>> = self
                .cards
                .iter()
                .chain(self.commanders.iter())
                .cloned()
                .collect();
            let fingerprint = DeckFingerprint::of_seat_all(
                &cards,
                &[],
                self.companion.as_ref(),
                &self.attractions,
                &self.contraptions,
                &self.stickers,
                &self.satchel,
            );
            match fingerprint {
                Ok(fingerprint) => {
                    if let DeckRef::Oracle {
                        cards: ids,
                        commanders: leaders,
                        ..
                    } = &mut self.deck
                    {
                        ids.append(leaders);
                    }
                    self.fingerprint = fingerprint;
                    self.cards = cards.into();
                    self.commanders = Arc::from([]);
                }
                Err(error) => {
                    tracing::error!(%error, "a deck's commanders could not join its library");
                }
            }
        }
        (self, issues)
    }

    /// The rules of `format`, under the `house` rules of the game, that the deck breaks, in the words
    /// of the deck check; none when the deck is legal there. They warn and never refuse the deck.
    ///
    /// A Commander table that relaxed a rule the deck's own check refused for (size, copies, colour
    /// identity, the pair of commanders) leaves that issue to the engine's `validate_seat` under the
    /// table's rules; every other issue of the deck's check stands. The engine judges a deck whose
    /// own check has nothing left.
    pub fn issues_in(&self, format: FormatKind, house: &HouseRules) -> Vec<Issue> {
        let none = HouseRules::default();
        let house = if format == FormatKind::Commander {
            house
        } else {
            &none
        };
        let own: Vec<Issue> = self
            .own_issues
            .iter()
            .filter(|issue| !issue.code.lifted_by(house))
            .cloned()
            .collect();
        if own.is_empty() {
            format_issues(
                format,
                &self.cards,
                &self.commanders,
                self.companion.as_ref(),
                house,
            )
        } else {
            own
        }
    }
}

/// The oracle id a definition was made for, in the spelling the database answers with.
fn oracle_of(card: &CardDefinition) -> Option<String> {
    card.identity
        .as_ref()
        .map(|identity| canonical(&identity.oracle_id))
}

/// Puts every seat on one definition per card: a card some seat pinned to a draft plays on that draft (the first
/// seat's) in every seat that holds it and does not play it by hand, so the recipe, the fingerprints and a resumed game agree whatever the
/// verdicts were when each seat chose.
pub(crate) fn unify_reads<'a>(
    decks: impl IntoIterator<Item = &'a mut ChosenDeck>,
) -> Result<(), FingerprintError> {
    let mut decks: Vec<&mut ChosenDeck> = decks.into_iter().collect();
    let mut chosen: BTreeMap<String, (String, Arc<CardDefinition>)> = BTreeMap::new();
    for deck in &decks {
        for (card, hash) in deck.reads() {
            if chosen.contains_key(card) {
                continue;
            }
            let held = deck
                .definitions()
                .find(|held| oracle_of(held).as_deref() == Some(card.as_str()));
            if let Some(held) = held {
                chosen.insert(card.clone(), (hash.clone(), Arc::clone(held)));
            }
        }
    }
    if chosen.is_empty() {
        return Ok(());
    }
    decks.iter_mut().try_for_each(|deck| deck.adopt(&chosen))
}

/// The choice of every seat of a lobby, and the decks the game was made with.
#[derive(Debug, Clone)]
pub(crate) struct SeatDecks {
    format: FormatKind,
    house_rules: HouseRules,
    seed: u64,
    /// What each seat plays until its holder chooses, and again once the seat is given back.
    defaults: Vec<Option<ChosenDeck>>,
    current: Vec<Option<ChosenDeck>>,
    /// The seats bots play, which every recipe it writes keeps.
    bots: Vec<crate::bots::BotSeat>,
    /// Whether the host set the teams again since the game was made.
    teams_set: bool,
    /// The Delves fight the game is, which every recipe it writes keeps.
    campaign: Option<mtg_campaign::FightPlan>,
    /// Whether the decks it was made with may be the players' own: a lobby that came back from its recipe, which tells the
    /// deck a player chose from the one the seat was made with no longer, or a table that plays again.
    of_players: bool,
    /// The log the game goes on from, for one played on from a replay: its seats keep the decks they have there.
    opening: Option<Arc<Vec<Event>>>,
}

impl SeatDecks {
    /// The lobby of a game made with `defaults`, one entry per seat; a seat without a deck cannot
    /// press Ready.
    pub(crate) fn new(format: FormatKind, seed: u64, defaults: Vec<Option<ChosenDeck>>) -> Self {
        SeatDecks {
            format,
            house_rules: HouseRules::default(),
            seed,
            current: defaults.clone(),
            defaults,
            bots: Vec::new(),
            teams_set: false,
            campaign: None,
            of_players: false,
            opening: None,
        }
    }

    /// The lobby of a game that goes on from the log `opening` in place of a new deal.
    #[must_use]
    pub(crate) fn with_opening(mut self, opening: Option<Arc<Vec<Event>>>) -> Self {
        self.opening = opening;
        self
    }

    /// The log the game goes on from, for one played on from a replay.
    pub(crate) fn opening(&self) -> Option<&Arc<Vec<Event>>> {
        self.opening.as_ref()
    }

    /// The lobby of a game whose `bots` seats are played by bots, which every recipe it writes keeps.
    #[must_use]
    pub(crate) fn with_bots(mut self, bots: Vec<crate::bots::BotSeat>) -> Self {
        self.bots = bots;
        self
    }

    /// Whether the decks the lobby was made with may be the players' own, which nobody else gets with the seat.
    #[must_use]
    pub(crate) fn of_players(mut self, on: bool) -> Self {
        self.of_players = on;
        self
    }

    /// Whether the game is a Delves fight.
    pub(crate) fn is_campaign(&self) -> bool {
        self.campaign.is_some()
    }

    /// The seats bots play.
    pub(crate) fn bots(&self) -> &[crate::bots::BotSeat] {
        &self.bots
    }

    /// Gives `seat` to `bot`, or to nobody's bot for `None`.
    pub(crate) fn set_bot(&mut self, seat: PlayerId, bot: Option<crate::bots::BotSeat>) {
        self.bots.retain(|held| held.seat != seat);
        self.bots.extend(bot);
        self.bots.sort_by_key(|held| held.seat);
    }

    /// The deck each seat played, for another game with it: one drawn at random goes by the name the start told.
    pub(crate) fn played(&self) -> Vec<Option<ChosenDeck>> {
        self.current
            .iter()
            .map(|deck| deck.clone().map(ChosenDeck::shown))
            .collect()
    }

    /// The lobby of a Delves fight, which every recipe it writes keeps.
    #[must_use]
    pub(crate) fn with_campaign(mut self, campaign: Option<mtg_campaign::FightPlan>) -> Self {
        self.campaign = campaign;
        self
    }

    /// The lobby of a game played under `house_rules`, which every recipe it writes keeps.
    #[must_use]
    pub(crate) fn with_house_rules(mut self, house_rules: HouseRules) -> Self {
        self.house_rules = house_rules;
        self
    }

    /// The lobby of a game stored in `recipe`, each seat on the deck the recipe names: a built-in deck by its id, a
    /// deck of oracle ids rebuilt from `catalog` as the game builds it ([`ChosenDeck::restored`]), its cards on the
    /// recipe's reads and the game's `conjured` cards. A Commander seat's stand-in and a built-in deck the server no
    /// longer has come back without a deck.
    pub(crate) fn of_recipe(
        recipe: &GameRecipe,
        catalog: &Catalog,
        conjured: &BTreeMap<String, Arc<CardDefinition>>,
    ) -> Result<Self, RecipeError> {
        let seats = recipe.resolve(catalog)?;
        let defaults = recipe
            .decks
            .iter()
            .zip(seats)
            .map(|(deck, cards)| match deck {
                DeckRef::Demo { id } => {
                    Ok(demo::find(id).and_then(|deck| ChosenDeck::demo(deck).ok()))
                }
                // Every seat holds the game's reads and conjured cards, so the recipe a changed seat writes keeps them.
                DeckRef::Oracle { .. } => ChosenDeck::restored(
                    deck,
                    cards,
                    recipe.format,
                    recipe.reads.clone(),
                    conjured.clone(),
                )
                .map(Some),
            })
            .collect::<Result<_, FingerprintError>>()?;
        let decks = SeatDecks::new(recipe.format, recipe.seed, defaults)
            .with_house_rules(recipe.house_rules.clone())
            .with_bots(recipe.bots.clone())
            .with_campaign(recipe.campaign.clone());
        Ok(decks.of_players(true))
    }

    /// What the table is told of `seat`'s deck.
    pub(crate) fn note(&self, seat: usize) -> Option<&SeatDeck> {
        self.current.get(seat)?.as_ref().map(ChosenDeck::note)
    }

    /// The seats whose deck was drawn at random, with its real name, in seat order: what the start tells the table.
    pub(crate) fn revealed(&self) -> Vec<(usize, String)> {
        self.current
            .iter()
            .enumerate()
            .filter_map(|(seat, deck)| Some((seat, deck.as_ref()?.revealed()?.to_owned())))
            .collect()
    }

    /// The seats whose deck list is public (an unchanged precon), in seat order.
    pub(crate) fn public_seats(&self) -> Vec<PlayerId> {
        self.current
            .iter()
            .enumerate()
            .filter(|(_, deck)| deck.as_ref().is_some_and(ChosenDeck::is_public))
            .map(|(seat, _)| PlayerId::from_index(seat))
            .collect()
    }

    /// The commanders `seat`'s deck leads; none while it has no deck.
    pub(crate) fn commanders(&self, seat: usize) -> &[Arc<CardDefinition>] {
        self.current
            .get(seat)
            .and_then(Option::as_ref)
            .map_or(&[], ChosenDeck::commanders)
    }

    /// Whether `seat` has a deck.
    pub(crate) fn has(&self, seat: usize) -> bool {
        self.current.get(seat).is_some_and(Option::is_some)
    }

    /// `seat` plays `deck` from now on; false for a seat the lobby does not have.
    pub(crate) fn choose(&mut self, seat: usize, deck: ChosenDeck) -> bool {
        match self.current.get_mut(seat) {
            Some(slot) => {
                *slot = Some(deck);
                true
            }
            None => false,
        }
    }

    /// `seat` goes back to the deck the game was made with, if it had one; that deck, for the
    /// library to follow. Where the decks may be the players' own ([`SeatDecks::of_players`]) a list that is not public may be the
    /// one of the player who leaves, so the seat goes back to none.
    pub(crate) fn reset(&mut self, seat: usize) -> Option<&ChosenDeck> {
        let anyones = |deck: &ChosenDeck| {
            !self.of_players
                || self.opening.is_some()
                || deck.is_public()
                || matches!(deck.deck, DeckRef::Demo { .. })
        };
        let default = self.defaults.get(seat)?.clone().filter(anyones);
        *self.current.get_mut(seat)? = default;
        self.current.get(seat)?.as_ref()
    }

    /// Puts the seats on one definition per card ([`unify_reads`]); the seats whose deck changed, with it.
    pub(crate) fn unify(&mut self) -> Result<Vec<(usize, ChosenDeck)>, FingerprintError> {
        let before: Vec<Option<DeckFingerprint>> = self
            .current
            .iter()
            .map(|d| d.as_ref().map(|d| d.fingerprint))
            .collect();
        unify_reads(self.current.iter_mut().flatten())?;
        Ok(self
            .current
            .iter()
            .enumerate()
            .filter(|(at, deck)| deck.as_ref().map(|d| d.fingerprint) != before[*at])
            .filter_map(|(at, deck)| deck.clone().map(|deck| (at, deck)))
            .collect())
    }

    /// Sets the teams every recipe it writes keeps.
    pub(crate) fn set_teams(&mut self, teams: Option<Teams>) {
        self.house_rules.teams = teams;
        self.teams_set = true;
    }

    /// Whether any seat plays something else than the deck the game was made with, or the teams were set again.
    pub(crate) fn changed(&self) -> bool {
        if self.teams_set {
            return true;
        }
        let named = |deck: &Option<ChosenDeck>| {
            deck.as_ref()
                .map(|deck| (deck.deck.clone(), deck.fingerprint, deck.reads.clone()))
        };
        self.current
            .iter()
            .map(named)
            .ne(self.defaults.iter().map(named))
    }

    /// The cards the chosen decks can conjure, by name; where two seats name one card the first wins.
    pub(crate) fn conjured(&self) -> BTreeMap<String, Arc<CardDefinition>> {
        let mut all = BTreeMap::new();
        for deck in self.current.iter().flatten() {
            for (name, card) in deck.conjured() {
                all.entry(name.clone()).or_insert_with(|| Arc::clone(card));
            }
        }
        all
    }

    /// The recipe of the game as the seats chose it; none while a seat has no deck.
    pub(crate) fn recipe(&self) -> Option<GameRecipe> {
        let chosen: Option<Vec<&ChosenDeck>> = self.current.iter().map(Option::as_ref).collect();
        self.recipe_of(&chosen?)
    }

    /// The recipe the lobby stores as it is now, a seat without a deck on the table's stand-in
    /// ([`ChosenDeck::stand_in`]), so a restart before the start comes back to the decks chosen so far.
    pub(crate) fn lobby_recipe(&self) -> Option<GameRecipe> {
        let stand_in = ChosenDeck::stand_in(self.format, &self.house_rules).ok()?;
        let held: Vec<&ChosenDeck> = self
            .current
            .iter()
            .map(|deck| deck.as_ref().unwrap_or(&stand_in))
            .collect();
        self.recipe_of(&held)
    }

    /// The recipe of the game with the seats on `chosen`.
    fn recipe_of(&self, chosen: &[&ChosenDeck]) -> Option<GameRecipe> {
        Some(GameRecipe {
            format: self.format,
            house_rules: self.house_rules.clone(),
            seed: self.seed,
            decks: chosen.iter().map(|deck| deck.recorded()).collect(),
            fingerprints: chosen.iter().map(|deck| deck.fingerprint).collect(),
            reads: merged_reads(chosen.iter().map(|deck| &deck.reads)),
            conjured: crate::recipe::fingerprints_of(&self.conjured()).ok()?,
            bots: self.bots.clone(),
            campaign: self.campaign.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a lobby's decks follow the seats: a seat plays what it chose until it is given back and then what the game was made with, a seat without a deck keeps the start's recipe from being written (the lobby stores it on a stand-in), and only a change from the creation decks asks for a new recipe; a lobby read back from its recipe has every seat on its deck with the note the table was told (a plain name for a recipe stored before the note). The fingerprint of a deck is the one its recipe rebuilds, whatever zones it fills, whatever table it sits at and whatever drafts other seats pin, and a card its owner plays by hand stays by hand. Only an unchanged precon is a public list, and its recipe keeps that. A commander table lifts the issues of the deck's own check that its relaxed rules replace, and a Normal game lifts none.
    use mtg_cards::deck::IssueCode;
    use mtg_cards::vanilla;
    use mtg_core::color::Color;

    use super::*;

    fn demo_deck(id: &str) -> ChosenDeck {
        ChosenDeck::demo(demo::find(id).unwrap()).unwrap()
    }

    fn stored_deck(name: &str) -> ChosenDeck {
        let cards: Vec<Arc<CardDefinition>> =
            std::iter::repeat_n(vanilla::basic_land(Color::Green), 60).collect();
        let note = SeatDeck {
            name: name.to_owned(),
            format: "modern".to_owned(),
            manual_cards: 3,
            warnings: 0,
        };
        ChosenDeck::stored(vec!["forest".to_owned(); 60], cards, note).unwrap()
    }

    fn issue(code: IssueCode) -> Issue {
        Issue {
            code,
            message: "x".to_owned(),
            zone: None,
            oracle_id: None,
            name: None,
        }
    }

    #[rstest::rstest]
    #[case::no_rules(HouseRules::default(), &[IssueCode::Copies, IssueCode::DeckSize])]
    #[case::one_lifted(deck_rules(|d| d.singleton = Some(false)), &[IssueCode::DeckSize])]
    #[case::both_lifted(deck_rules(|d| { d.singleton = Some(false); d.deck_size = Some(60); }), &[])]
    #[case::another_rule(deck_rules(|d| d.color_identity = Some(false)), &[IssueCode::Copies, IssueCode::DeckSize])]
    fn a_commander_table_lifts_the_issues_of_the_rules_it_relaxed(
        #[case] house: HouseRules,
        #[case] left: &[IssueCode],
    ) {
        let (commander, library) = demo::commander_stand_in();
        let note = SeatDeck {
            name: "x".to_owned(),
            format: "commander".to_owned(),
            manual_cards: 0,
            warnings: 0,
        };
        let own = vec![issue(IssueCode::Copies), issue(IssueCode::DeckSize)];
        let chosen = ChosenDeck::led(vec![], library, vec![], vec![commander], note)
            .unwrap()
            .with_own_issues(own);
        let codes: Vec<IssueCode> = chosen
            .issues_in(FormatKind::Commander, &house)
            .into_iter()
            .map(|issue| issue.code)
            .collect();
        // What is left of the deck's own check is all that is said; when nothing is left, the engine
        // judges the deck under the table's rules (a 100-card deck against a 60-card table).
        let expected: Vec<IssueCode> = if left.is_empty() {
            vec![IssueCode::DeckSize]
        } else {
            left.to_vec()
        };
        assert_eq!(codes, expected);
        // A Normal game has no deck rules to lift anything.
        let normal: Vec<IssueCode> = chosen
            .issues_in(FormatKind::Normal, &house)
            .into_iter()
            .map(|issue| issue.code)
            .collect();
        assert_eq!(normal, [IssueCode::Copies, IssueCode::DeckSize]);
    }

    fn deck_rules(set: impl FnOnce(&mut mtg_core::house::DeckRules)) -> HouseRules {
        let mut deck = mtg_core::house::DeckRules::default();
        set(&mut deck);
        HouseRules {
            deck,
            ..HouseRules::default()
        }
    }

    fn lobby() -> SeatDecks {
        SeatDecks::new(
            FormatKind::Normal,
            7,
            vec![Some(demo_deck("mono-green")), None],
        )
    }

    /// `card` as the database hosts it: made for the oracle id `id`, whose subtype `text` tells one draft from another.
    fn hosted(id: &str, text: &str) -> Arc<CardDefinition> {
        let mut card = (*vanilla::basic_land(Color::Green)).clone();
        id.clone_into(&mut card.name);
        card.subtypes = vec![mtg_core::card::Subtype(text.to_owned())];
        card.identity = Some(mtg_cards::CardIdentity {
            oracle_id: id.to_owned(),
            printing_id: None,
        });
        Arc::new(card)
    }

    /// A led deck with cards in every zone a seat can start with, all of them `text`'s definitions, with `by_hand` played by
    /// hand from the definition `by hand`.
    fn deck_of_every_zone(text: &str, by_hand: &[&str]) -> ChosenDeck {
        let id = |id: &str| id.to_owned();
        let card = |id: &str| {
            let hand = by_hand.contains(&id);
            hosted(id, if hand { "by hand" } else { text })
        };
        let ride = AttractionCard {
            card: card("ride"),
            lights: mtg_core::attraction::Lights::of([2, 6]),
        };
        let note = SeatDeck {
            name: "Every zone".to_owned(),
            format: "commander".to_owned(),
            manual_cards: 0,
            warnings: 0,
        };
        let deck = ChosenDeck::led(
            vec![id("a"), id("b")],
            vec![card("a"), card("b")],
            vec![id("lead")],
            vec![card("lead")],
            note,
        );
        deck.and_then(|deck| deck.with_companion(id("friend"), card("friend")))
            .and_then(|deck| deck.with_attractions(vec![(id("ride"), ride)]))
            .and_then(|deck| deck.with_contraptions(vec![(id("gear"), card("gear"))]))
            .and_then(|deck| deck.with_stickers(vec![(id("sheet"), card("sheet"))]))
            // An earned card is never one its owner plays by hand.
            .and_then(|deck| deck.with_satchel(&[(id("a"), hosted("a", text))]))
            .unwrap()
            .with_by_hand(by_hand.iter().map(|id| (*id).to_owned()).collect())
    }

    /// The seat's cards as a resumed game builds them from the recipe, when every card's automatic definition is `text`'s.
    fn rebuilt(deck: &ChosenDeck, text: &str) -> DeckFingerprint {
        let ids = ["a", "b", "lead", "friend", "ride", "gear", "sheet"];
        let hosting = |text: &str| ids.map(|id| (id.to_owned(), hosted(id, text)));
        let catalog = crate::recipe::Catalog::new(hosting(text)).with_by_hand(hosting("by hand"));
        let recipe = crate::recipe::GameRecipe::normal(1, [deck.reference().clone()]);
        let seats = recipe.resolve(&catalog).unwrap();
        seats[0].fingerprint().unwrap()
    }

    #[rstest::rstest]
    fn the_fingerprint_of_a_deck_is_the_one_its_recipe_rebuilds(
        #[values(FormatKind::Normal, FormatKind::Commander)] format: FormatKind,
        #[values(&[], &["a"], &["lead", "ride", "gear"])] by_hand: &[&str],
        #[values(false, true)] unified: bool,
    ) {
        let house = HouseRules::default();
        let (mut deck, _) = deck_of_every_zone("one", by_hand).for_table(format, &house);
        let mut text = "one";
        if unified {
            // Another seat plays every card on a draft of its own.
            let hash = |id: &str| (id.to_owned(), "hash".to_owned());
            let ids = ["a", "b", "lead", "friend", "ride", "gear", "sheet"];
            let other = deck_of_every_zone("two", &[]).with_reads(ids.map(hash).into());
            let mut seats = [other, deck];
            unify_reads(&mut seats).unwrap();
            let [_, own] = seats;
            deck = own;
            text = "two";
        }
        assert_eq!(*deck.fingerprint(), rebuilt(&deck, text));
        for card in deck.cards().iter().chain(deck.commanders()) {
            if by_hand.contains(&card.name.as_str()) {
                assert_eq!(
                    card.subtypes,
                    hosted("a", "by hand").subtypes,
                    "{}",
                    card.name
                );
            }
        }
    }

    #[test]
    fn a_built_in_deck_tells_the_table_its_name_and_no_manual_cards() {
        let deck = demo_deck("mono-red");
        assert_eq!(
            deck.note(),
            &SeatDeck {
                name: "Mono Red Giants".into(),
                format: "normal".into(),
                manual_cards: 0,
                warnings: 0,
            }
        );
        assert_eq!(deck.cards().len(), 60);
        assert_eq!(
            deck.fingerprint(),
            &DeckFingerprint::of(deck.cards()).unwrap(),
            "the fingerprint is the one of the cards the engine is given"
        );
    }

    #[test]
    fn a_seat_has_a_deck_once_it_chooses_one() {
        let mut decks = lobby();
        assert!(decks.has(0) && !decks.has(1) && !decks.has(2));
        assert_eq!(decks.note(1), None);
        assert!(decks.choose(1, stored_deck("Burn")));
        assert_eq!(decks.note(1).map(|n| n.name.as_str()), Some("Burn"));
        assert!(!decks.choose(2, stored_deck("Burn")), "no such seat");
    }

    #[test]
    fn a_seat_given_back_returns_to_the_deck_the_game_was_made_with() {
        let mut decks = lobby();
        decks.choose(0, stored_deck("Burn"));
        decks.choose(1, stored_deck("Control"));
        assert_eq!(
            decks.reset(0).map(|deck| deck.note().name.clone()),
            Some("Mono Green Stompers".to_owned())
        );
        assert!(decks.reset(1).is_none(), "it was made without one");
        assert!(!decks.has(1));
    }

    #[test]
    fn the_recipe_waits_for_every_seat_and_names_each_deck_with_its_fingerprint() {
        let mut decks = lobby();
        assert_eq!(decks.recipe(), None, "a seat has no deck");
        let stored = decks.lobby_recipe().unwrap();
        assert_eq!(
            stored.decks[1],
            DeckRef::Demo {
                id: demo::stand_in().id.into()
            },
            "the lobby stores a seat without a deck on its stand-in"
        );
        decks.choose(1, stored_deck("Burn"));
        assert_eq!(decks.lobby_recipe(), decks.recipe());
        let recipe = decks.recipe().unwrap();
        assert_eq!(recipe.seed, 7);
        assert_eq!(
            recipe.decks,
            [
                DeckRef::Demo {
                    id: "mono-green".into()
                },
                stored_deck("Burn").recorded()
            ]
        );
        let DeckRef::Oracle { note, .. } = &recipe.decks[1] else {
            panic!("a stored deck is named by oracle ids");
        };
        assert_eq!(note.as_ref().map(|n| n.name.as_str()), Some("Burn"));
        assert_eq!(recipe.fingerprints.len(), 2);
        assert_eq!(recipe.fingerprints[1], *stored_deck("Burn").fingerprint());
    }

    #[test]
    fn only_a_deck_other_than_the_one_the_game_was_made_with_is_a_change() {
        let mut decks = lobby();
        assert!(!decks.changed());
        decks.choose(0, demo_deck("mono-green"));
        assert!(!decks.changed(), "the same deck again changes nothing");
        decks.choose(0, demo_deck("mono-red"));
        assert!(decks.changed());
        decks.reset(0);
        assert!(!decks.changed());
        decks.choose(1, stored_deck("Burn"));
        assert!(decks.changed(), "a seat made without a deck chose one");
    }

    fn forests() -> Catalog {
        Catalog::new([("forest".to_owned(), vanilla::basic_land(Color::Green))])
    }

    #[rstest::rstest]
    #[case::chosen_by_name(stored_deck("Burn"), "Burn", None)]
    #[case::drawn_at_random(stored_deck("Burn").hidden_as("Random deck"), "Random deck", Some("Burn"))]
    fn a_lobby_read_back_from_its_recipe_keeps_every_deck_as_the_table_was_told_it(
        #[case] stored: ChosenDeck,
        #[case] shown: &str,
        #[case] revealed: Option<&str>,
    ) {
        let mut made = SeatDecks::new(
            FormatKind::Normal,
            3,
            vec![Some(demo_deck("mono-white")), Some(stored.clone()), None],
        );
        made.choose(2, ChosenDeck::commander_stand_in().unwrap());
        let recipe = made.recipe().unwrap();
        let decks = SeatDecks::of_recipe(&recipe, &forests(), &BTreeMap::new()).unwrap();
        assert_eq!(
            decks.note(0).map(|n| n.name.as_str()),
            Some("Mono White Weenies")
        );
        assert_eq!(decks.note(1), Some(stored.note()));
        assert_eq!(decks.note(1).map(|n| n.name.as_str()), Some(shown));
        assert_eq!(
            decks.revealed(),
            revealed.map_or_default(|name| vec![(1, name.to_owned())])
        );
        let back = decks.current[1].as_ref().unwrap();
        assert_eq!(back.fingerprint(), stored.fingerprint());
        assert_eq!(back.reference(), stored.reference());
        assert!(!decks.has(2), "a stand-in is no deck");
        assert!(!decks.changed());
    }

    #[rstest::rstest]
    #[case::a_stored_deck(stored_deck("Burn"), &[])]
    #[case::a_precon(stored_deck("Precon").public_list(), &[1])]
    #[case::a_precon_less_a_card(stored_deck("Precon").public_list().without(&["Forest".to_owned()]).unwrap(), &[])]
    #[case::a_precon_drawn_at_random(stored_deck("Precon").public_list().hidden_as("Random deck"), &[1])]
    fn only_an_unchanged_precon_is_a_public_list_and_its_recipe_keeps_it(
        #[case] stored: ChosenDeck,
        #[case] public: &[usize],
    ) {
        let public: Vec<PlayerId> = public.iter().copied().map(PlayerId::from_index).collect();
        let made = SeatDecks::new(
            FormatKind::Normal,
            3,
            vec![Some(demo_deck("mono-white")), Some(stored)],
        );
        assert_eq!(made.public_seats(), public);
        let recipe = made.recipe().unwrap();
        let decks = SeatDecks::of_recipe(&recipe, &forests(), &BTreeMap::new()).unwrap();
        assert_eq!(decks.public_seats(), public);
    }

    #[test]
    fn a_recipe_stored_before_the_note_brings_its_deck_back_under_a_plain_name() {
        let recipe = GameRecipe::normal(3, [DeckRef::oracle(vec!["forest".into(); 60])]);
        let decks = SeatDecks::of_recipe(&recipe, &forests(), &BTreeMap::new()).unwrap();
        assert_eq!(decks.note(0).map(|n| n.name.as_str()), Some(RESTORED_NAME));
        assert_eq!(
            *decks.current[0].as_ref().unwrap().fingerprint(),
            *stored_deck("x").fingerprint()
        );
    }
}

#[cfg(test)]
mod printing_tests {
    //! Goal: a chosen deck takes the printing of each deck line for the cards of its library, its commanders and its companion, keeps them in its recipe, keeps its fingerprint, and ignores a list that names none and a built-in deck; a Delves card given up leaves one library copy, its recipe line and printing, and the fingerprint.
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use mtg_cards::vanilla;
    use mtg_core::color::Color;
    use rstest::rstest;

    use super::*;
    use crate::cards::identified;

    fn card(name: &str, id: &str) -> Arc<CardDefinition> {
        let bare = vanilla::creature(name, 1, &[Color::Green], 2, 2);
        Arc::new(identified((*bare).clone(), id))
    }

    fn deck() -> ChosenDeck {
        let note = SeatDeck {
            name: "Greens".to_owned(),
            format: "commander".to_owned(),
            manual_cards: 0,
            warnings: 0,
        };
        let bear = card("Bear", "bear");
        let library = vec![bear.clone(), bear, card("Elk", "elk")];
        ChosenDeck::led(
            vec!["bear".into(), "bear".into(), "elk".into()],
            library,
            vec!["chief".into()],
            vec![card("Chief", "chief")],
            note,
        )
        .unwrap()
        .with_companion("pal".into(), card("Pal", "pal"))
        .unwrap()
    }

    fn printing(card: &CardDefinition) -> Option<&str> {
        card.identity.as_ref()?.printing_id.as_deref()
    }

    #[rstest]
    #[case::each_position(vec![Some("a"), Some("b"), None, Some("c"), Some("d")])]
    #[case::copies_in_one_printing(vec![Some("a"), Some("a"), Some("e"), None, None])]
    #[case::only_the_companion(vec![None, None, None, None, Some("d")])]
    fn a_position_takes_the_printing_of_its_line(#[case] printings: Vec<Option<&str>>) {
        let printings: Vec<Option<String>> = printings
            .into_iter()
            .map(|p| p.map(str::to_owned))
            .collect();
        let plain = deck();
        let printed = deck().with_printings(printings.clone());
        let seen: Vec<Option<&str>> = printed
            .cards()
            .iter()
            .chain(printed.commanders())
            .chain(printed.companion())
            .map(|card| printing(card))
            .collect();
        let wanted: Vec<Option<&str>> = printings.iter().map(Option::as_deref).collect();
        assert_eq!(seen, wanted);
        assert_eq!(printed.fingerprint(), plain.fingerprint());
        assert_eq!(printed.cards().len(), 3);
        assert_eq!(printed.commanders().len(), 1);
        // The recipe of a lobby with the deck names the printings.
        let decks = SeatDecks::new(FormatKind::Commander, 1, vec![Some(printed)]);
        let recipe = decks.recipe().unwrap();
        assert!(
            matches!(&recipe.decks[0], DeckRef::Oracle { printings: kept, .. } if kept == &printings)
        );
    }

    #[test]
    fn a_list_that_names_nothing_and_a_built_in_deck_stay_as_they_are() {
        let plain = deck();
        let same = deck().with_printings(vec![None; 5]);
        assert_eq!(same.reference(), plain.reference());
        assert!(same.cards().iter().all(|card| printing(card).is_none()));
        let demo = ChosenDeck::demo(demo::find("mono-green").unwrap()).unwrap();
        let named = demo.clone().with_printings(vec![Some("x".to_owned()); 60]);
        assert_eq!(named.reference(), demo.reference());
        assert!(named.cards().iter().all(|card| card.identity.is_none()));
    }

    #[test]
    fn a_card_given_up_leaves_the_library_the_recipe_and_the_fingerprint_once() {
        let printings: Vec<Option<String>> = ["a", "b", "c"]
            .into_iter()
            .map(|p| Some(p.to_owned()))
            .chain([None, None])
            .collect();
        let full = deck().with_printings(printings);
        let less = full
            .clone()
            .without(&["Bear".to_owned(), "Wolf".to_owned()])
            .unwrap();
        let names: Vec<&str> = less.cards().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            ["Bear", "Elk"],
            "one copy goes; a card the deck lacks is nothing"
        );
        assert_eq!(less.commanders().len(), 1);
        assert!(less.companion().is_some());
        assert_ne!(less.fingerprint(), full.fingerprint());
        let DeckRef::Oracle {
            cards, printings, ..
        } = less.reference()
        else {
            panic!("a stored deck")
        };
        assert_eq!(cards, &["bear", "elk"]);
        let kept: Vec<Option<&str>> = printings.iter().map(Option::as_deref).collect();
        assert_eq!(kept, [Some("b"), Some("c"), None, None]);
        // Nothing given up and a built-in deck stay as they are.
        assert_eq!(deck().without(&[]).unwrap().reference(), deck().reference());
        let demo = ChosenDeck::demo(demo::find("mono-green").unwrap()).unwrap();
        let trimmed = demo.clone().without(&["Forest".to_owned()]).unwrap();
        assert_eq!(trimmed.cards().len(), demo.cards().len());
    }
}
