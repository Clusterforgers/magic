//! The card definition the engine plays: printed characteristics and the abilities it runs.
//!
//! The server assembles one per oracle card from the imported record and the rules data
//! ([`crate::assemble()`]); the test helpers in [`crate::vanilla`] build the plain ones directly.

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_core::card::{CardType, CardTypes, Subtype, Supertype};
use mtg_core::color::{Color, ColorSet};
use mtg_core::mana::{ManaCost, ManaType};
use serde::{Deserialize, Serialize};

use crate::ability::Ability;
use crate::compile::{ClauseKind, classify_clause};
use crate::effect::{Effect, Mode, is_false};
use crate::keyword::Keyword;
use crate::modify::Modification;
use crate::printed_lines::{PrintedLine, PrintedLines};
use crate::trigger::TriggerPattern;
use crate::value::Amount;

/// `{T}: Add one mana of a fixed type`; shaped so costs and choices can extend it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ManaAbility {
    /// The mana produced.
    pub produces: ManaType,
}

/// An ability printed on a card; the card DSL will add variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum AbilityDef {
    /// A tap-for-mana ability.
    Mana(ManaAbility),
}

/// Whether a count is zero, so serialization can leave it out (serde hands over a reference).
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(count: &u8) -> bool {
    *count == 0
}

/// A clause of a card's rules text that the engine does not run: the table follows it by hand.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ManualClause {
    /// The clause as the card prints it.
    pub text: String,
    /// Why the engine leaves it to the table, in plain words.
    pub reason: String,
    /// The event a triggered clause waits for, when its words read: the engine logs the clause as due when it happens.
    /// Read again from the text at every assembly, so it is never serialised and no fingerprint changes with it.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub when: Option<TriggerPattern>,
}

impl ManualClause {
    /// A clause with `text` and `reason` and no event read.
    pub fn new(text: impl Into<String>, reason: impl Into<String>) -> ManualClause {
        ManualClause {
            text: text.into(),
            reason: reason.into(),
            when: None,
        }
    }

    /// The clause with its event read from its text ([`crate::compile::by_hand_event`]); `names` are its face's names.
    #[must_use]
    pub fn reading_when(mut self, names: &[String]) -> ManualClause {
        self.when = crate::compile::by_hand_event(&self.text, names);
        self
    }

    /// Whether its controller owes it when a spell or ability of its card resolves, so that the table asks them to
    /// apply it then: false when every line of the clause is an activated or loyalty ability, which a player uses when
    /// it matters and which a resolution does not call for. A clause that reads as anything else is owed.
    pub fn owed_at_resolution(&self) -> bool {
        let standing = |line: &str| {
            matches!(
                classify_clause(line, false),
                ClauseKind::Activated | ClauseKind::Loyalty
            )
        };
        let mut lines = self
            .text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .peekable();
        lines.peek().is_none() || lines.any(|line| !standing(line))
    }
}

/// Which printed card a definition is: what a client needs to find its image and text. The server sets it; the rules
/// never read it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CardIdentity {
    /// The Scryfall oracle id of the card.
    pub oracle_id: String,
    /// The Scryfall id of the printing the deck chose; left out when it chose none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub printing_id: Option<String>,
}

// The printing only labels the art, so a game hashes the same whichever printings its decks chose.
impl std::hash::Hash for CardIdentity {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.oracle_id.hash(state);
    }
}

/// How the faces of a card with more than one are used (CR 708 to 715).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Layout {
    /// One face.
    #[default]
    Normal,
    /// A split card (CR 709): both halves everywhere but on the stack, where only the half cast counts.
    Split,
    /// A card with an Adventure (CR 715): the permanent card everywhere but on the stack cast as the Adventure.
    Adventure,
    /// A modal double-faced card (CR 712): the front face everywhere but on the stack and the battlefield, where the face chosen counts.
    ModalDfc,
    /// A transforming double-faced card (CR 712.3): the front face everywhere but on the battlefield, where the face it is turned to counts.
    Transform,
    /// A flip card (CR 710): its top half everywhere but on the battlefield, where a flipped permanent is its bottom half.
    Flip,
    /// A prepare card: its creature face everywhere; the second face is the spell a prepared permanent lets its controller cast a copy of.
    Prepare,
}

impl Layout {
    /// The layout a Scryfall `layout` keyword names, if the engine plays it.
    pub fn from_scryfall(keyword: &str) -> Option<Layout> {
        match keyword {
            "split" => Some(Layout::Split),
            "adventure" => Some(Layout::Adventure),
            "modal_dfc" => Some(Layout::ModalDfc),
            "transform" => Some(Layout::Transform),
            "flip" => Some(Layout::Flip),
            "prepare" => Some(Layout::Prepare),
            _ => None,
        }
    }

    /// Whether this is the layout of a card with a single face, so serialization can leave it out.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    pub const fn is_normal(&self) -> bool {
        matches!(self, Layout::Normal)
    }
}

/// The static, printed side of a card.
///
/// A field added after the first fingerprints were stored is left out of the serialized form while it
/// holds its default (`docs/server.md`, deck check), so older decks keep their fingerprints.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CardDefinition {
    /// Card name.
    pub name: String,
    /// Mana cost without its `{X}` symbols; `None` for cards without a cost (lands).
    pub mana_cost: Option<ManaCost>,
    /// How many `{X}` symbols the printed cost holds. The engine cannot pay them yet, so such a card
    /// is not offered as castable.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub x_in_cost: u8,
    /// Supertypes.
    pub supertypes: BTreeSet<Supertype>,
    /// Card types.
    pub types: BTreeSet<CardType>,
    /// Subtypes in printed order.
    pub subtypes: Vec<Subtype>,
    /// Printed power (creatures).
    pub power: Option<i32>,
    /// Printed toughness (creatures).
    pub toughness: Option<i32>,
    /// Starting loyalty (planeswalkers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loyalty: Option<u32>,
    /// Starting defense (battles).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defense: Option<u32>,
    /// The colors a color indicator gives (CR 204), when the mana cost does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_indicator: Option<ColorSet>,
    /// Printed abilities.
    pub abilities: Vec<AbilityDef>,
    /// The rules the effect pipeline runs (spells, activated abilities and the like), shared by every copy of the card.
    ///
    /// An ability is named by its index in this list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Arc<Ability>>,
    /// How the faces of the card are used; the fields above are the card outside the stack and the battlefield.
    #[serde(default, skip_serializing_if = "Layout::is_normal")]
    pub layout: Layout,
    /// The clauses of this face's rules text the engine does not run. Every seat reads them as the card's own text; the
    /// card is cast and resolves without them and its controller does them by hand.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual: Vec<ManualClause>,
    /// Whether this face runs on a player's read: its rules are a draft the checker could not prove, approved by a
    /// player (`docs/cards-dsl.md`, Read tier). The table shows it; a resolution that fails is then left to the table.
    #[serde(default, skip_serializing_if = "is_false")]
    pub read: bool,
    /// Whether this face runs on a draft no player has read yet (`Unverified`): the table shows it apart from a read.
    /// A [`Shown`] flag, so a read given during a game changes no deck fingerprint and no state hash.
    #[serde(skip)]
    pub unverified: Shown,
    /// Whether the engine runs part of this face's rules and leaves the rest to the table (`Partial`), as against a card
    /// played wholly by hand (`Manual`, whose `manual` is its whole text).
    #[serde(default, skip_serializing_if = "is_false")]
    pub partial: bool,
    /// Every face of a card with more than one, in Scryfall's order, each with its own rules; empty for a card with one face.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<CardDefinition>,
    /// The keywords that let the card be a commander beside another (Partner, Partner with, a partner group, Choose a
    /// Background, Doctor's companion), read from its printed text whatever its support, since a deck rule needs no engine
    /// support; never serialized, so fingerprints and stored rules do not see it.
    #[serde(skip)]
    pub pairing: Vec<Keyword>,
    /// Whether the printed card has an activated ability (CR 602), read from its text whatever its support, for the
    /// companion conditions that ask it; never serialized.
    #[serde(skip)]
    pub activated: bool,
    /// Which printed card this is, on the card and on each of its faces; never serialized, so fingerprints and stored
    /// rules do not see it.
    #[serde(skip)]
    pub identity: Option<CardIdentity>,
    /// What the card has to do with a meld group (CR 713); never serialized.
    #[serde(skip)]
    pub meld: Meld,
    /// The printed line of each rule whose line is certain, for the rules the card writer cannot word; never serialized.
    #[serde(skip)]
    pub printed: PrintedLines,
}

/// A flag the table shows that is no part of what a card is: equal to any other and hashed as nothing, and left out of
/// the JSON where it is used, so it changes no fingerprint or state hash.
#[derive(Debug, Clone, Copy, Default)]
pub struct Shown(pub bool);

impl PartialEq for Shown {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Shown {}

impl std::hash::Hash for Shown {
    fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}

/// A card of a meld group: equal to any other and hashed as nothing, since the printed card decides it, so it changes no
/// state hash.
#[derive(Debug, Clone, Copy, Default)]
pub struct Meld {
    /// Whether the card is a meld card, which can't be turned face down (CR 713.7).
    pub card: bool,
    /// The color identity of the cards a meld result melds from, which its own identity takes in (CR 903.4); set by whoever
    /// holds the whole meld group ([`CardDefinition::with_meld_identity`]).
    pub identity: ColorSet,
}

impl PartialEq for Meld {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Meld {}

impl std::hash::Hash for Meld {
    fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}

impl CardDefinition {
    /// A blank definition with just a name.
    pub fn new(name: impl Into<String>) -> Self {
        CardDefinition {
            name: name.into(),
            mana_cost: None,
            x_in_cost: 0,
            supertypes: BTreeSet::new(),
            types: BTreeSet::new(),
            subtypes: Vec::new(),
            power: None,
            toughness: None,
            loyalty: None,
            defense: None,
            color_indicator: None,
            abilities: Vec::new(),
            rules: Vec::new(),
            layout: Layout::Normal,
            manual: Vec::new(),
            read: false,
            unverified: Shown(false),
            partial: false,
            faces: Vec::new(),
            identity: None,
            pairing: Vec::new(),
            activated: false,
            meld: Meld::default(),
            printed: PrintedLines::default(),
        }
    }

    /// The printed line of `rules`, a rule of this card or of one of its faces.
    pub fn printed_line(&self, rules: &Ability) -> Option<&PrintedLine> {
        self.sides().find_map(|side| side.printed.of(rules))
    }

    /// The words, as printed, of the triggered ability `rules` that this card, or one of its faces, gives to an object.
    pub fn printed_granted(&self, rules: &Ability) -> Option<&str> {
        self.sides().find_map(|side| side.printed.granted(rules))
    }

    /// The sentence of this card, or of one of its faces, that sets up the delayed trigger that does `effects`.
    pub fn printed_later(&self, effects: &[Effect]) -> Option<&str> {
        self.sides().find_map(|side| side.printed.later(effects))
    }

    /// The printed words of the mode at `index` of the modal rule of this card, or of one of its faces, with `modes`.
    pub fn printed_mode(&self, modes: &[Mode], index: usize) -> Option<&str> {
        let line = self.sides().find_map(|side| side.printed.of_modes(modes))?;
        line.modes.get(index).map(String::as_str)
    }

    /// The card itself and then each of its faces.
    fn sides(&self) -> impl Iterator<Item = &CardDefinition> {
        std::iter::once(self).chain(&self.faces)
    }

    /// Sets the faces of a card with more than one and how they are used.
    #[must_use]
    pub fn with_faces(mut self, layout: Layout, faces: Vec<CardDefinition>) -> Self {
        self.layout = layout;
        self.faces = faces;
        self
    }

    /// The face `index` of a card with several faces, or the card itself when it has none.
    pub fn face(&self, index: u8) -> &CardDefinition {
        self.faces.get(usize::from(index)).unwrap_or(self)
    }

    /// The names the card has: both halves' for a split card that is no single half (CR 709.4a), else its one.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        let halves: &[CardDefinition] = if self.layout == Layout::Split {
            &self.faces
        } else {
            &[]
        };
        halves
            .is_empty()
            .then_some(self.name.as_str())
            .into_iter()
            .chain(halves.iter().map(|half| half.name.as_str()))
    }

    /// Whether the card is a double-faced one, whose second face is its back (CR 712): it can be turned over.
    pub const fn turns_over(&self) -> bool {
        matches!(self.layout, Layout::Transform | Layout::ModalDfc)
    }

    /// Whether a permanent copies the card with its second part: the bottom half of a flip card, which a status and no
    /// copiable value turns up, a prepare spell or an Adventure (CR 710.1c, 715.2b, 723.2b).
    pub const fn copies_whole(&self) -> bool {
        matches!(
            self.layout,
            Layout::Flip | Layout::Prepare | Layout::Adventure
        )
    }

    /// The faces an exception of a copy effect changes with the card: every one but a prepare spell or an Adventure (CR 723.3c).
    pub fn faces_excepted(&mut self) -> impl Iterator<Item = &mut CardDefinition> {
        let most = if matches!(self.layout, Layout::Prepare | Layout::Adventure) {
            1
        } else {
            self.faces.len()
        };
        self.faces.iter_mut().take(most)
    }

    /// Whether the card is a Room (CR 709.5): a split card whose halves are doors a permanent locks and unlocks.
    pub fn is_room(&self) -> bool {
        self.layout == Layout::Split
            && self
                .faces
                .iter()
                .any(|face| face.subtypes.iter().any(|subtype| subtype.0 == "Room"))
    }

    /// Whether the card has more than one face.
    pub fn is_multi_face(&self) -> bool {
        !self.faces.is_empty()
    }

    /// The card as a whole and each of its faces: every definition a rule of the card may be printed on.
    pub fn each_face(&self) -> impl Iterator<Item = &CardDefinition> {
        std::iter::once(self).chain(self.faces.iter())
    }

    /// Sets the mana cost.
    #[must_use]
    pub fn with_mana_cost(mut self, cost: ManaCost) -> Self {
        self.mana_cost = Some(cost);
        self
    }

    /// Sets the number of `{X}` symbols in the printed cost.
    #[must_use]
    pub fn with_x_in_cost(mut self, x: u8) -> Self {
        self.x_in_cost = x;
        self
    }

    /// Sets the starting loyalty.
    #[must_use]
    pub fn with_loyalty(mut self, loyalty: u32) -> Self {
        self.loyalty = Some(loyalty);
        self
    }

    /// Sets the starting defense.
    #[must_use]
    pub fn with_defense(mut self, defense: u32) -> Self {
        self.defense = Some(defense);
        self
    }

    /// Adds the color identity of the cards this meld result melds from to its own (CR 903.4: a meld result is in the
    /// identity of the group it comes from, as Scryfall gives it).
    #[must_use]
    pub fn with_meld_identity(mut self, pieces: ColorSet) -> Self {
        self.meld.identity = pieces.iter().fold(self.meld.identity, ColorSet::with);
        self
    }

    /// Sets the colors of a color indicator.
    #[must_use]
    pub fn with_color_indicator(mut self, colors: ColorSet) -> Self {
        self.color_indicator = Some(colors);
        self
    }

    /// Adds a card type.
    #[must_use]
    pub fn with_type(mut self, ty: CardType) -> Self {
        self.types.insert(ty);
        self
    }

    /// Adds a supertype.
    #[must_use]
    pub fn with_supertype(mut self, supertype: Supertype) -> Self {
        self.supertypes.insert(supertype);
        self
    }

    /// Adds a subtype.
    #[must_use]
    pub fn with_subtype(mut self, subtype: impl Into<String>) -> Self {
        self.subtypes.push(Subtype(subtype.into()));
        self
    }

    /// Sets printed power and toughness.
    #[must_use]
    pub fn with_power_toughness(mut self, power: i32, toughness: i32) -> Self {
        self.power = Some(power);
        self.toughness = Some(toughness);
        self
    }

    /// Adds a printed ability.
    #[must_use]
    pub fn with_ability(mut self, ability: AbilityDef) -> Self {
        self.abilities.push(ability);
        self
    }

    /// Adds a rules ability for the effect pipeline.
    #[must_use]
    pub fn with_rules(mut self, ability: Ability) -> Self {
        self.rules.push(Arc::new(ability));
        self
    }

    /// Adds a clause of the rules text the engine does not run.
    #[must_use]
    pub fn with_manual(mut self, text: impl Into<String>, reason: impl Into<String>) -> Self {
        self.manual.push(ManualClause::new(text, reason));
        self
    }

    /// Whether some clause left to the table is owed when a spell or ability of this card resolves: what holds its
    /// controller at the by-hand window ([`ManualClause::owed_at_resolution`]).
    pub fn manual_owed(&self) -> bool {
        self.manual.iter().any(ManualClause::owed_at_resolution)
    }

    /// The basic land for `color`, or Wastes for `None`.
    pub fn basic_land(color: Option<Color>) -> Self {
        let (name, subtype, mana) = match color {
            Some(Color::White) => ("Plains", Some("Plains"), ManaType::White),
            Some(Color::Blue) => ("Island", Some("Island"), ManaType::Blue),
            Some(Color::Black) => ("Swamp", Some("Swamp"), ManaType::Black),
            Some(Color::Red) => ("Mountain", Some("Mountain"), ManaType::Red),
            Some(Color::Green) => ("Forest", Some("Forest"), ManaType::Green),
            None => ("Wastes", None, ManaType::Colorless),
        };
        let land = CardDefinition::new(name)
            .with_supertype(Supertype::Basic)
            .with_type(CardType::Land)
            .with_ability(AbilityDef::Mana(ManaAbility { produces: mana }));
        match subtype {
            Some(s) => land.with_subtype(s),
            None => land,
        }
    }

    /// Whether the card has `ty` among its printed types.
    pub fn is_type(&self, ty: CardType) -> bool {
        self.types.contains(&ty)
    }

    /// The names of the cards its abilities (and its faces') can conjure, copy as a token or meld into, each once.
    pub fn conjured_names(&self) -> BTreeSet<String> {
        fn walk(value: &serde_json::Value, names: &mut BTreeSet<String>) {
            match value {
                serde_json::Value::Object(map) => {
                    // The names a copy of a named card may be chosen from ("Create a copy of the card with the chosen name").
                    if let Some(words) = map
                        .get("OptionsNotNoted")
                        .and_then(serde_json::Value::as_array)
                    {
                        names.extend(
                            words
                                .iter()
                                .filter_map(serde_json::Value::as_str)
                                .map(str::to_owned),
                        );
                    }
                    // A Room picked at random among named cards, for a token copy of one of its halves.
                    if let Some(words) = map
                        .get("CleRoomHalf")
                        .and_then(|half| half.get("from"))
                        .and_then(serde_json::Value::as_array)
                    {
                        let words = words.iter().filter_map(serde_json::Value::as_str);
                        names.extend(words.map(str::to_owned));
                    }
                    if let Some(name) = map
                        .get("Conjure")
                        .and_then(|conjure| conjure.get("name"))
                        .and_then(serde_json::Value::as_str)
                    {
                        names.insert(name.to_owned());
                    }
                    // The melded card of a meld pair comes from the same cards (CR 712.4).
                    if let Some(name) = map
                        .get("Meld")
                        .and_then(|meld| meld.get("into"))
                        .and_then(serde_json::Value::as_str)
                    {
                        names.insert(name.to_owned());
                    }
                    // A token that is a copy of a named card is made from the same cards ("Create a Tarmogoyf token").
                    if let Some(name) = map
                        .get("token")
                        .and_then(|token| token.get("Card"))
                        .and_then(serde_json::Value::as_str)
                    {
                        names.insert(name.to_owned());
                    }
                    for inner in map.values() {
                        walk(inner, names);
                    }
                }
                serde_json::Value::Array(items) => {
                    for inner in items {
                        walk(inner, names);
                    }
                }
                _ => {}
            }
        }
        let mut names = BTreeSet::new();
        if let Ok(value) = serde_json::to_value(self) {
            walk(&value, &mut names);
        }
        names
    }

    /// The tokens its abilities (and those of its faces) create, each once in the order written: a predefined token by
    /// its file, a described one as written, a sized one with a fixed size at that size. A copy of an object or a token
    /// whose size is counted as it is made is left out, since nothing fixes what it is.
    pub fn made_tokens(&self) -> Vec<crate::card::TokenSpec> {
        #[derive(Deserialize, PartialEq)]
        struct Made {
            token: crate::effect::TokenRef,
        }
        let Ok(value) = serde_json::to_value(self) else {
            return Vec::new();
        };
        let mut specs: Vec<crate::card::TokenSpec> = Vec::new();
        for made in Self::tagged_inners::<Made>(&value, "CreateToken") {
            let spec = match made.token {
                crate::effect::TokenRef::Named(id) => crate::builtin::library()
                    .ok()
                    .and_then(|library| library.token(&id))
                    .map(|file| file.token.clone()),
                crate::effect::TokenRef::Custom(spec) => Some(*spec),
                crate::effect::TokenRef::Sized {
                    size: Amount::Fixed(power),
                    toughness,
                    token,
                } => match toughness {
                    None => Some(power),
                    Some(Amount::Fixed(toughness)) => Some(toughness),
                    Some(_) => None,
                }
                .map(|toughness| crate::card::TokenSpec {
                    power: Some(power),
                    toughness: Some(toughness),
                    ..*token
                }),
                _ => None,
            };
            if let Some(spec) = spec
                && !specs.contains(&spec)
            {
                specs.push(spec);
            }
        }
        specs
    }

    /// The conditions it asks and the amounts it counts "as you cast this spell" (`Condition::AsCast`,
    /// `Amount::CountedAsCast`), each once.
    pub fn as_cast_asks(&self) -> (Vec<crate::value::Condition>, Vec<crate::value::Amount>) {
        let Ok(value) = serde_json::to_value(self) else {
            return (Vec::new(), Vec::new());
        };
        (
            Self::tagged_inners(&value, "AsCast"),
            Self::tagged_inners(&value, "CountedAsCast"),
        )
    }

    /// What every `{tag: inner}` in a serialized form holds, read as `T`, each once.
    fn tagged_inners<T: serde::de::DeserializeOwned + PartialEq>(
        value: &serde_json::Value,
        tag: &str,
    ) -> Vec<T> {
        fn walk<T: serde::de::DeserializeOwned + PartialEq>(
            value: &serde_json::Value,
            tag: &str,
            found: &mut Vec<T>,
        ) {
            match value {
                serde_json::Value::Object(map) => {
                    if let Some(inner) = map.get(tag)
                        && let Ok(read) = serde_json::from_value(inner.clone())
                        && !found.contains(&read)
                    {
                        found.push(read);
                    }
                    for inner in map.values() {
                        walk(inner, tag, found);
                    }
                }
                serde_json::Value::Array(items) => {
                    for inner in items {
                        walk(inner, tag, found);
                    }
                }
                _ => {}
            }
        }
        let mut found = Vec::new();
        walk(value, tag, &mut found);
        found
    }

    /// Printed types as a compact set.
    pub fn type_set(&self) -> CardTypes {
        self.types.iter().copied().collect()
    }

    /// Printed colors: those of the color indicator if it has one (CR 204), otherwise those of the
    /// mana cost (CR 105.2).
    pub fn colors(&self) -> ColorSet {
        self.color_indicator
            .unwrap_or_else(|| self.mana_cost.as_ref().map_or_default(ManaCost::colors))
    }

    /// Mana value of the card (0 without a cost).
    pub fn mana_value(&self) -> u32 {
        self.mana_cost.as_ref().map_or(0, ManaCost::mana_value)
    }

    /// This definition with the abilities of every definition of `cards` in the order given and none of its own, for a
    /// merged permanent (CR 729.2): its other characteristics stay.
    #[must_use]
    pub fn with_abilities_of<'a>(
        mut self,
        cards: impl IntoIterator<Item = &'a CardDefinition>,
    ) -> CardDefinition {
        self.rules.clear();
        self.abilities.clear();
        self.manual.clear();
        for card in cards {
            self.rules.extend(card.rules.iter().cloned());
            self.abilities.extend(card.abilities.iter().copied());
            self.manual.extend(card.manual.iter().cloned());
        }
        self
    }

    /// The half `index` of a Room as a Room of that one door, whose "when you unlock this door" names it (CR 709.5,
    /// 707.2): what a copy of one half is. `None` for a card that is no Room and a half it does not have.
    pub fn cle_half(&self, index: usize) -> Option<CardDefinition> {
        let mut half = self.faces.get(index).filter(|_| self.is_room())?.clone();
        let rules = half.rules.iter().map(|rule| (**rule).clone()).collect();
        half.rules = crate::dk1c5_rooms::dk1c5_this_door(rules, 0)
            .into_iter()
            .map(Arc::new)
            .collect();
        let mut room = half.clone();
        room.layout = Layout::Split;
        room.faces = vec![half];
        Some(room)
    }

    /// The copiable values of this face (CR 707.2): what it prints, as a card of one face. A copy of a face of a card
    /// with several faces has the values of that face alone (CR 707.8); a Room keeps both doors, since which half each
    /// characteristic is in is a copiable value of its own (CR 709.5a), a flip card both halves, since a copy of it can
    /// be flipped and whether it is flipped is no copiable value (CR 707.2, 710.1c), and a preparation card its prepare
    /// spell (CR 723.2b).
    #[must_use]
    pub fn copiable(&self) -> CardDefinition {
        let mut values = self.clone();
        if values.is_room() || values.copies_whole() {
            return values;
        }
        values.layout = Layout::Normal;
        values.faces.clear();
        values
    }

    /// Applies one exception of a copy effect to these copiable values (CR 707.9b): types, subtypes and creature types, a supertype taken away, a
    /// keyword or an ability, colours set or added, a fixed power and toughness. False, with nothing changed, for any other
    /// modification.
    pub fn except(&mut self, modification: &Modification) -> bool {
        // Each door of a copy of a Room, half of a flip card and face of a double-faced one is what the exception makes of it.
        for face in self.faces_excepted() {
            if !face.except(modification) {
                return false;
            }
        }
        match modification {
            Modification::AddType(ty) => {
                self.types.insert(*ty);
            }
            Modification::AddSubtype(subtype) => {
                if !self.subtypes.contains(subtype) {
                    self.subtypes.push(subtype.clone());
                }
            }
            Modification::SetTypes(types) => {
                self.types = types.iter().copied().collect();
                // A creature type needs the type it is a type of (CR 205.3d).
                if !self.is_type(CardType::Creature) && !self.is_type(CardType::Kindred) {
                    self.subtypes.retain(|subtype| !subtype.is_creature_type());
                }
            }
            // "except it's a Zombie": the creature types are these alone; the other subtypes stay (CR 205.1b).
            Modification::SetCreatureTypes(types) => {
                self.without_defined(defines_creature_types);
                self.subtypes.retain(|subtype| !subtype.is_creature_type());
                for subtype in types {
                    if !self.subtypes.contains(subtype) {
                        self.subtypes.push(subtype.clone());
                    }
                }
            }
            // "it's a Treasure artifact": the artifact types are these alone (CR 205.1a).
            Modification::Cle2SetArtifactTypes(types) => {
                self.subtypes.retain(|subtype| !subtype.is_artifact_type());
                for subtype in types {
                    if !self.subtypes.contains(subtype) {
                        self.subtypes.push(subtype.clone());
                    }
                }
            }
            Modification::RemoveSupertype(supertype) => {
                self.supertypes.retain(|kept| kept != supertype);
            }
            Modification::AddSupertype(supertype) => {
                self.supertypes.insert(*supertype);
            }
            Modification::SetName(name) => self.name.clone_from(name),
            Modification::AddKeyword(keyword) => {
                self.rules.push(Arc::new(Ability::Keyword(keyword.clone())));
            }
            Modification::RemoveKeyword(keyword) => self
                .rules
                .retain(|rule| !matches!(&**rule, Ability::Keyword(had) if had == keyword)),
            Modification::GrantAbility(ability) => self.rules.push(Arc::clone(ability)),
            Modification::SetColors(colors) => {
                self.without_defined(defines_colors);
                self.color_indicator = Some(
                    colors
                        .iter()
                        .fold(ColorSet::EMPTY, |set, color| set.with(*color)),
                );
            }
            // "except it's red in addition to its other colors".
            Modification::AddColors(colors) => {
                let had = self.colors();
                self.color_indicator = Some(colors.iter().fold(had, |set, color| set.with(*color)));
            }
            Modification::SetPT {
                power: Amount::Fixed(power),
                toughness: Amount::Fixed(toughness),
            } => {
                self.power = Some(*power);
                self.toughness = Some(*toughness);
                self.without_defined(defines_size);
            }
            Modification::SetLoyalty(Amount::Fixed(loyalty)) => {
                self.loyalty = Some(u32::try_from(*loyalty).unwrap_or(0));
            }
            _ => return false,
        }
        true
    }

    /// Drops what the characteristic-defining abilities say of a characteristic the exceptions of a copy set, which
    /// `defines` tells: a copy does not copy those abilities (CR 707.9d), so a creature whose power counts something
    /// copies as the set size, and a changeling as the set creature types. An ability that defines something else as
    /// well keeps that.
    fn without_defined(&mut self, defines: fn(&Modification) -> bool) {
        self.rules = std::mem::take(&mut self.rules)
            .into_iter()
            .filter_map(|rule| match &*rule {
                Ability::Keyword(Keyword::Changeling)
                    if defines(&Modification::AddAllCreatureTypes) =>
                {
                    None
                }
                Ability::Keyword(Keyword::Devoid) if defines(&Modification::SetColors(vec![])) => {
                    None
                }
                Ability::Static {
                    affected,
                    mods,
                    condition,
                    defining: true,
                    from,
                } if mods.iter().any(defines) => {
                    let kept: Vec<Modification> = mods
                        .iter()
                        .filter(|change| !defines(change))
                        .cloned()
                        .collect();
                    (!kept.is_empty()).then(|| {
                        Arc::new(Ability::Static {
                            affected: affected.clone(),
                            mods: kept,
                            condition: condition.clone(),
                            defining: true,
                            from: *from,
                        })
                    })
                }
                _ => Some(rule),
            })
            .collect();
    }
}

/// Whether a characteristic-defining ability sets power or toughness with the change.
const fn defines_size(change: &Modification) -> bool {
    matches!(
        change,
        Modification::SetPT { .. } | Modification::SetPower(_) | Modification::SetToughness(_)
    )
}

/// Whether a characteristic-defining ability says a color with the change.
const fn defines_colors(change: &Modification) -> bool {
    matches!(
        change,
        Modification::SetColors(_) | Modification::AddColors(_) | Modification::SetCommanderColor
    )
}

/// Whether a characteristic-defining ability says a creature type with the change.
fn defines_creature_types(change: &Modification) -> bool {
    match change {
        Modification::AddAllCreatureTypes | Modification::SetCreatureTypes(_) => true,
        Modification::AddSubtype(subtype) => subtype.is_creature_type(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: card definition helpers derive colors, values and basic lands consistently, and a clause left to the table is owed when a spell or ability of its card resolves unless every line of it is an activated or loyalty ability.
    use super::*;
    use rstest::rstest;

    use crate::effect::Effect;
    use crate::refs::Ref;

    #[test]
    fn a_copy_may_add_a_color_to_those_it_has() {
        let mut bear = CardDefinition::new("Bear");
        bear.color_indicator = Some(ColorSet::EMPTY.with(Color::Green));
        assert!(bear.except(&Modification::AddColors(vec![Color::Red])));
        assert_eq!(
            bear.colors(),
            ColorSet::EMPTY.with(Color::Green).with(Color::Red)
        );
    }

    /// A copy whose exceptions set power and toughness keeps no characteristic-defining ability that sizes it, keeps
    /// what such an ability says of anything else, and keeps every other static (CR 707.9d).
    #[rstest]
    #[case::power_counted(
        r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":{"Count":[{"Type":"Creature"}]},"toughness":4}}],"defining":true}}"#,
        None
    )]
    #[case::toughness_alone(
        r#"{"Static":{"affected":"This","mods":[{"SetToughness":{"Count":[{"Type":"Land"}]}}],"defining":true}}"#,
        None
    )]
    #[case::colors_beside_the_size(
        r#"{"Static":{"affected":"This","mods":[{"SetColors":["Red"]},{"SetPower":3}],"defining":true}}"#,
        Some(r#"{"Static":{"affected":"This","mods":[{"SetColors":["Red"]}],"defining":true}}"#)
    )]
    #[case::not_defining(
        r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":1,"toughness":1}}]}}"#,
        Some(r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":1,"toughness":1}}]}}"#)
    )]
    fn a_copy_sized_by_its_exceptions_drops_the_abilities_that_size_it(
        #[case] rule: &str,
        #[case] kept: Option<&str>,
    ) {
        let parse = |json: &str| serde_json::from_str::<Ability>(json).unwrap();
        let mut goyf = CardDefinition::new("Goyf")
            .with_type(CardType::Creature)
            .with_rules(parse(rule));
        let sized = Modification::SetPT {
            power: Amount::Fixed(2),
            toughness: Amount::Fixed(2),
        };
        assert!(goyf.except(&sized));
        assert_eq!((goyf.power, goyf.toughness), (Some(2), Some(2)));
        let kept: Vec<Ability> = kept.into_iter().map(parse).collect();
        let rules: Vec<Ability> = goyf.rules.iter().map(|rule| (**rule).clone()).collect();
        assert_eq!(rules, kept);
    }

    /// A copy whose exceptions set its colors or its creature types keeps no characteristic-defining ability that says them;
    /// one that adds to them keeps it (CR 707.9d).
    #[rstest]
    #[case::changeling_made_a_zombie(
        r#"{"Keyword":"Changeling"}"#,
        r#"{"SetCreatureTypes":["Zombie"]}"#,
        false
    )]
    #[case::changeling_also_a_zombie(
        r#"{"Keyword":"Changeling"}"#,
        r#"{"AddSubtype":"Zombie"}"#,
        true
    )]
    #[case::changeling_made_black(
        r#"{"Keyword":"Changeling"}"#,
        r#"{"SetColors":["Black"]}"#,
        true
    )]
    #[case::changeling_made_an_artifact(
        r#"{"Keyword":"Changeling"}"#,
        r#"{"AddType":"Artifact"}"#,
        true
    )]
    #[case::devoid_made_black(r#"{"Keyword":"Devoid"}"#, r#"{"SetColors":["Black"]}"#, false)]
    #[case::devoid_also_black(r#"{"Keyword":"Devoid"}"#, r#"{"AddColors":["Black"]}"#, true)]
    #[case::every_type_made_a_zombie(
        r#"{"Static":{"affected":"This","mods":["AddAllCreatureTypes"],"defining":true}}"#,
        r#"{"SetCreatureTypes":["Zombie"]}"#,
        false
    )]
    #[case::also_a_cleric_made_a_zombie(
        r#"{"Static":{"affected":"This","mods":[{"AddSubtype":"Cleric"}],"defining":true}}"#,
        r#"{"SetCreatureTypes":["Zombie"]}"#,
        false
    )]
    #[case::also_a_gate_made_a_zombie(
        r#"{"Static":{"affected":"This","mods":[{"AddSubtype":"Gate"}],"defining":true}}"#,
        r#"{"SetCreatureTypes":["Zombie"]}"#,
        true
    )]
    #[case::all_colors_made_none(
        r#"{"Static":{"affected":"This","mods":[{"SetColors":["White","Blue"]}],"defining":true}}"#,
        r#"{"SetColors":[]}"#,
        false
    )]
    #[case::an_effect_on_itself(
        r#"{"Static":{"affected":"This","mods":["AddAllCreatureTypes"]}}"#,
        r#"{"SetCreatureTypes":["Zombie"]}"#,
        true
    )]
    fn a_copy_drops_the_abilities_that_define_what_its_exceptions_set(
        #[case] rule: &str,
        #[case] exception: &str,
        #[case] kept: bool,
    ) {
        let rule: Ability = serde_json::from_str(rule).unwrap();
        let mut copy = CardDefinition::new("Copied")
            .with_type(CardType::Creature)
            .with_rules(rule);
        assert!(copy.except(&serde_json::from_str(exception).unwrap()));
        assert_eq!(copy.rules.len(), usize::from(kept));
    }

    #[test]
    fn the_names_a_card_can_conjure_are_those_of_its_conjure_effects() {
        let conjure = |name: &str| -> Effect {
            serde_json::from_str(&format!(
                r#"{{"Conjure":{{"name":"{name}","zone":"Hand"}}}}"#
            ))
            .unwrap()
        };
        let card = CardDefinition::new("Maker").with_rules(Ability::Spell {
            targets: Vec::new(),
            effects: vec![conjure("Ponder"), conjure("Ponder"), conjure("Mox Opal")],
        });
        let names: Vec<String> = card.conjured_names().into_iter().collect();
        assert_eq!(names, ["Mox Opal", "Ponder"]);
        assert!(CardDefinition::new("Bear").conjured_names().is_empty());
    }

    #[rstest]
    #[case::tap_ability(
        "{T}: Draw a card. Activate only if you created a token this turn.",
        false
    )]
    #[case::mana_ability("{T}: Add {C}.", false)]
    #[case::cost_word("Sacrifice a creature: You gain 1 life.", false)]
    #[case::loyalty_abilities(
        "+1: Draw a card.\n\u{2212}2: Destroy target creature.\n0: Scry 1.",
        false
    )]
    #[case::two_activated_lines("{2}: Scry 1.\n{T}, Sacrifice ~: Draw a card.", false)]
    #[case::triggered("Whenever an enchantment you control enters, draw a card.", true)]
    #[case::ability_word_trigger(
        "Landfall \u{2014} Whenever a land enters under your control, draw a card.",
        true
    )]
    #[case::additional_cost(
        "As an additional cost to cast this spell, you may sacrifice one or more creatures. When you do, copy this spell for each creature sacrificed this way.",
        true
    )]
    #[case::spell_effect("Each player draws two cards.", true)]
    #[case::keyword("Cascade", true)]
    #[case::one_standing_among_others("{T}: Draw a card.\nWhen ~ enters, you gain 2 life.", true)]
    #[case::empty("", true)]
    fn a_clause_is_owed_at_resolution_unless_it_is_only_activated_or_loyalty_abilities(
        #[case] text: &str,
        #[case] owed: bool,
    ) {
        let clause = ManualClause::new(text, "you apply this by hand");
        assert_eq!(clause.owed_at_resolution(), owed, "{text}");
    }

    #[rstest]
    #[case::no_clause(&[], false)]
    #[case::only_a_mana_ability(&["{T}: Add {C}."], false)]
    #[case::only_a_loyalty_clause(&["+1: Draw a card.\n\u{2212}2: Destroy target creature."], false)]
    #[case::two_standing_clauses(&["{T}: Add {C}.", "{2}, {T}: Draw a card."], false)]
    #[case::only_a_trigger(&["Whenever this creature dies, each opponent loses 1 life."], true)]
    #[case::a_trigger_among_standing_clauses(&["{T}: Add {C}.", "When ~ enters, you gain 2 life."], true)]
    fn a_card_owes_its_controller_when_some_clause_is_owed_at_resolution(
        #[case] clauses: &[&str],
        #[case] owed: bool,
    ) {
        let card = clauses
            .iter()
            .fold(CardDefinition::new("Held"), |card, text| {
                card.with_manual(*text, "you apply this by hand")
            });
        assert_eq!(card.manual_owed(), owed, "{clauses:?}");
    }

    fn legendary_elf() -> CardDefinition {
        CardDefinition::new("Elf Lord")
            .with_supertype(Supertype::Legendary)
            .with_supertype(Supertype::Snow)
            .with_type(CardType::Creature)
            .with_subtype("Elf")
            .with_power_toughness(2, 2)
    }

    #[rstest]
    #[case::legendary(Modification::RemoveSupertype(Supertype::Legendary), &[Supertype::Snow], &[CardType::Creature], true)]
    #[case::a_supertype_it_lacks(Modification::RemoveSupertype(Supertype::Basic), &[Supertype::Legendary, Supertype::Snow], &[CardType::Creature], true)]
    #[case::legendary_added(Modification::AddSupertype(Supertype::Basic), &[Supertype::Basic, Supertype::Legendary, Supertype::Snow], &[CardType::Creature], true)]
    #[case::only_an_artifact(Modification::SetTypes(vec![CardType::Artifact]), &[Supertype::Legendary, Supertype::Snow], &[CardType::Artifact], false)]
    #[case::an_artifact_creature(Modification::SetTypes(vec![CardType::Artifact, CardType::Creature]), &[Supertype::Legendary, Supertype::Snow], &[CardType::Artifact, CardType::Creature], true)]
    fn the_exceptions_of_a_copy_take_a_supertype_away_and_set_the_types(
        #[case] exception: Modification,
        #[case] supertypes: &[Supertype],
        #[case] types: &[CardType],
        #[case] keeps_the_elf: bool,
    ) {
        let mut values = legendary_elf();
        assert!(values.except(&exception));
        assert_eq!(values.supertypes, supertypes.iter().copied().collect());
        assert_eq!(values.types, types.iter().copied().collect());
        assert_eq!(
            values.subtypes.iter().any(|subtype| subtype.0 == "Elf"),
            keeps_the_elf
        );
    }

    #[rstest]
    #[case::a_treasure(vec!["Treasure"], &["Treasure", "Elf"])]
    #[case::the_type_it_has(vec!["Equipment"], &["Equipment", "Elf"])]
    #[case::none(vec![], &["Elf"])]
    fn cle2_an_exception_of_artifact_types_replaces_only_the_artifact_types(
        #[case] set: Vec<&str>,
        #[case] expected: &[&str],
    ) {
        let mut values = legendary_elf();
        values.subtypes.insert(0, Subtype("Equipment".to_owned()));
        let set = set
            .into_iter()
            .map(|name| Subtype(name.to_owned()))
            .collect();
        assert!(values.except(&Modification::Cle2SetArtifactTypes(set)));
        let mut names: Vec<&str> = values.subtypes.iter().map(|s| s.0.as_str()).collect();
        names.sort_unstable();
        let mut expected = expected.to_vec();
        expected.sort_unstable();
        assert_eq!(names, expected);
    }

    #[rstest]
    #[case::a_zombie(vec!["Zombie"], &["Equipment", "Zombie"])]
    #[case::two_types(vec!["Zombie", "Wizard"], &["Equipment", "Zombie", "Wizard"])]
    #[case::no_creature_type(vec![], &["Equipment"])]
    #[case::the_type_it_has(vec!["Elf"], &["Equipment", "Elf"])]
    fn g12b_an_exception_of_creature_types_replaces_only_the_creature_types(
        #[case] set: Vec<&str>,
        #[case] subtypes: &[&str],
    ) {
        let mut values = legendary_elf().with_subtype("Equipment");
        let set = set.into_iter().map(|s| Subtype(s.into())).collect();
        assert!(values.except(&Modification::SetCreatureTypes(set)));
        let found: Vec<&str> = values.subtypes.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(found, subtypes);
        assert!(values.types.contains(&CardType::Creature));
    }

    #[rstest]
    #[case::to_a_colorless_card("{3}", &[Color::Red], &[Color::Red])]
    #[case::to_its_cost_colors("{G}{U}", &[Color::Red], &[Color::Blue, Color::Red, Color::Green])]
    #[case::a_color_it_has("{R}", &[Color::Red], &[Color::Red])]
    #[case::nothing_added("{W}", &[], &[Color::White])]
    fn r300_an_exception_adds_colors_to_those_of_the_cost(
        #[case] cost: &str,
        #[case] added: &[Color],
        #[case] colors: &[Color],
    ) {
        let mut values = legendary_elf().with_mana_cost(ManaCost::parse(cost).unwrap());
        assert!(values.except(&Modification::AddColors(added.to_vec())));
        let wanted = colors
            .iter()
            .fold(ColorSet::EMPTY, |set, color| set.with(*color));
        assert_eq!(values.colors(), wanted);
    }

    #[rstest]
    #[case(Some(Color::White), "Plains", ManaType::White)]
    #[case(Some(Color::Blue), "Island", ManaType::Blue)]
    #[case(Some(Color::Black), "Swamp", ManaType::Black)]
    #[case(Some(Color::Red), "Mountain", ManaType::Red)]
    #[case(Some(Color::Green), "Forest", ManaType::Green)]
    #[case(None, "Wastes", ManaType::Colorless)]
    fn basic_lands_tap_for_their_own_mana(
        #[case] color: Option<Color>,
        #[case] name: &str,
        #[case] mana: ManaType,
    ) {
        let land = CardDefinition::basic_land(color);
        assert_eq!(land.name, name);
        assert!(land.is_type(CardType::Land));
        assert!(land.supertypes.contains(&Supertype::Basic));
        assert_eq!(
            land.abilities,
            vec![AbilityDef::Mana(ManaAbility { produces: mana })]
        );
        assert!(land.colors().is_empty());
        assert_eq!(land.mana_value(), 0);
    }

    #[rstest]
    #[case("{1}{G}", 2, "G")]
    #[case("{W}{U}{B}", 3, "WUB")]
    #[case("{3}", 3, "")]
    #[case::hybrid("{1}{R/W}{R/W}", 3, "WR")]
    #[case::monocolored_hybrid("{2/G}", 2, "G")]
    #[case::phyrexian("{2}{U/P}", 3, "U")]
    #[case::colorless_hybrid("{C/B}", 1, "B")]
    #[case::colorless_phyrexian("{8}{C/P}{C/P}", 10, "")]
    fn colors_and_value_come_from_the_cost(
        #[case] cost: &str,
        #[case] value: u32,
        #[case] colors: &str,
    ) {
        let card = CardDefinition::new("X")
            .with_type(CardType::Creature)
            .with_mana_cost(ManaCost::parse(cost).unwrap());
        assert_eq!(card.mana_value(), value);
        let expected: ColorSet = colors.chars().filter_map(Color::from_symbol).collect();
        assert_eq!(card.colors(), expected);
    }

    #[test]
    fn type_set_matches_declared_types() {
        let card = CardDefinition::new("X")
            .with_type(CardType::Artifact)
            .with_type(CardType::Creature);
        let set = card.type_set();
        assert!(set.contains(CardType::Artifact) && set.contains(CardType::Creature));
        assert!(!set.contains(CardType::Land));
    }

    #[rstest]
    #[case::indicator_beats_the_cost("{2}{G}", Some("U"), "U")]
    #[case::indicator_without_a_cost("", Some("WB"), "WB")]
    #[case::indicator_of_nothing("{1}{R}", Some(""), "")]
    #[case::cost_when_there_is_no_indicator("{1}{R}", None, "R")]
    fn a_color_indicator_replaces_the_colors_of_the_cost(
        #[case] cost: &str,
        #[case] indicator: Option<&str>,
        #[case] expected: &str,
    ) {
        let letters =
            |text: &str| -> ColorSet { text.chars().filter_map(Color::from_symbol).collect() };
        let mut card = CardDefinition::new("X").with_type(CardType::Creature);
        if !cost.is_empty() {
            card = card.with_mana_cost(ManaCost::parse(cost).unwrap());
        }
        if let Some(indicator) = indicator {
            card = card.with_color_indicator(letters(indicator));
        }
        assert_eq!(card.colors(), letters(expected));
    }

    #[rstest]
    #[case::adds_to_the_cost_colors("{1}{R}", &[Color::Black], "RB")]
    #[case::adds_to_a_colorless_card("{3}", &[Color::Black], "B")]
    #[case::keeps_a_color_it_had("{B}", &[Color::Black], "B")]
    #[case::adds_nothing("{G}", &[], "G")]
    fn r301_a_copy_in_addition_to_its_colors_keeps_its_own(
        #[case] cost: &str,
        #[case] added: &[Color],
        #[case] expected: &str,
    ) {
        let letters =
            |text: &str| -> ColorSet { text.chars().filter_map(Color::from_symbol).collect() };
        let mut card = CardDefinition::new("X")
            .with_type(CardType::Creature)
            .with_mana_cost(ManaCost::parse(cost).unwrap());
        assert!(card.except(&Modification::AddColors(added.to_vec())));
        assert_eq!(card.colors(), letters(expected));
    }

    #[test]
    fn fields_added_later_stay_out_of_the_stored_form_until_they_are_used() {
        let plain = CardDefinition::basic_land(Some(Color::Green));
        let json = serde_json::to_value(&plain).unwrap();
        let keys: BTreeSet<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let expected = [
            "abilities",
            "mana_cost",
            "name",
            "power",
            "subtypes",
            "supertypes",
            "toughness",
            "types",
        ];
        assert_eq!(keys, expected.into_iter().collect());
        assert_eq!(
            serde_json::from_value::<CardDefinition>(json).unwrap(),
            plain
        );

        let used = CardDefinition::new("Y")
            .with_x_in_cost(2)
            .with_loyalty(3)
            .with_defense(4)
            .with_color_indicator(ColorSet::EMPTY.with(Color::Blue))
            .with_rules(Ability::Spell {
                targets: vec![],
                effects: vec![Effect::Draw {
                    bind: None,
                    who: Ref::You,
                    count: Amount::one(),
                }],
            });
        let json = serde_json::to_value(&used).unwrap();
        for key in [
            "x_in_cost",
            "loyalty",
            "defense",
            "color_indicator",
            "rules",
        ] {
            assert!(json.get(key).is_some(), "{key} is stored once it is used");
        }
        assert_eq!(
            serde_json::from_value::<CardDefinition>(json).unwrap(),
            used
        );
    }
}
