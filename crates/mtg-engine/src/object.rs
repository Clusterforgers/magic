//! Game objects: cards, tokens and abilities on the stack, with their zone and permanent state.

use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_cards::definition::Layout;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::{CastWay, CounterKind};
use mtg_core::card::{CardType, CardTypes};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaType};
use serde::{Deserialize, Serialize};

use crate::abilities::AbilityObject;
use crate::choose::Choices;
use crate::copies::CopyEffect;
use crate::hash::stable_hash;
use crate::merged::Merged;
use crate::zones::Zone;

/// What a game object is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ObjectKind {
    /// A card (a spell on the stack is its card).
    #[default]
    Card,
    /// A token.
    Token,
    /// An activated or triggered ability on the stack.
    Ability,
    /// An emblem in its owner's command zone (CR 114).
    Emblem,
    /// A dungeon in its owner's command zone (CR 309).
    Dungeon,
    /// The initiative in its holder's command zone (CR 725).
    Initiative,
    /// The monarch's title in its holder's command zone (CR 725.2).
    Monarch,
    /// A player's speed in their command zone (CR 702.179d).
    Speed,
    /// The radiation of a player with rad counters in their command zone (CR 728.1).
    Radiation,
}

impl ObjectKind {
    /// Whether this is a card, so serialization can leave it out.
    pub const fn is_card(&self) -> bool {
        matches!(self, ObjectKind::Card)
    }
}

/// A reference to an object that notices when the object has become a new one by changing zones (CR 400.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ObjectRef {
    /// The object.
    pub id: ObjectId,
    /// Its zone-change counter when the reference was taken.
    pub counter: u32,
}

/// What the controller of a permanent chose as it entered the battlefield, which the permanent remembers for its
/// abilities to read (CR 614.1c).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Chosen {
    /// A colour.
    Color(mtg_core::color::Color),
    /// One or more colours, in the order they were chosen.
    Colors(Vec<mtg_core::color::Color>),
    /// A creature type.
    CreatureType(mtg_core::card::Subtype),
    /// A colour and a creature type chosen together ("choose a color and a creature type").
    ColorAndType(mtg_core::color::Color, mtg_core::card::Subtype),
    /// A planeswalker type (CR 205.3j).
    R6700PlaneswalkerType(mtg_core::card::Subtype),
    /// A land type, which a landwalk the source grants names (CR 702.14).
    LandType(mtg_core::card::Subtype),
    /// Several land types, in the order they were chosen ("the first chosen type").
    LandTypes(Vec<mtg_core::card::Subtype>),
    /// A player (public, like every choice made as a permanent enters).
    Player(PlayerId),
    /// Several different players ("choose two players"), in the order they were chosen.
    Players(Vec<PlayerId>),
    /// A card type.
    CardType(mtg_core::card::CardType),
    /// A card name (CR 201.3).
    Name(String),
    /// A number.
    Number(u32),
    /// One of the words a choice offered.
    Word(String),
    /// Several of the words a choice offered, in the order they were chosen ("choose two abilities from among first
    /// strike, vigilance, and lifelink").
    Words(Vec<String>),
    /// A player and a card name chosen together ("choose an opponent and a card name").
    R111PlayerAndName(PlayerId, String),
    /// Several card names, in the order they were named ("you and an opponent each choose a card name").
    R111Names(Vec<String>),
    /// A colour and a player chosen together ("choose a color and an opponent").
    R115ColorAndPlayer(mtg_core::color::Color, PlayerId),
    /// A creature card name and a creature type chosen together ("choose a creature card name and a creature type").
    R121NameAndType(String, mtg_core::card::Subtype),
    /// The chapter a Saga with read ahead was chosen to enter at (CR 702.155).
    Chapter(u32),
}

/// Why an object lies face down (CR 708): the rules read that it does, who may look at it and what made it so. A zone
/// change clears it, because the object is then a new one (CR 400.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum FaceDown {
    /// A card foretold (CR 702.143a) on the turn with this number: it stays in exile and only its owner may look at it.
    Foretold {
        /// The number of the turn it was foretold in.
        turn: u32,
    },
    /// A spell or permanent cast face down for its morph or megamorph (CR 702.37): a 2/2 creature with no name, cost, colour,
    /// type besides creature or ability (CR 708.2a) that only its controller may look at.
    Morph,
    /// A spell or permanent cast face down for its disguise (CR 702.168): as a morph, with ward {2}.
    Disguise,
    /// A permanent an effect turned face down as a 2/2 Horror creature ("They're 2/2 Horror creatures"): as a morph, with
    /// the creature type Horror (CR 708.2a); turned face up only for a morph or disguise cost of its own.
    R6701Horror,
    /// A card put onto the battlefield face down by manifest (CR 701.40a): as a morph, a 2/2 creature that only its controller
    /// may look at; it can be turned face up for its mana cost when it is a creature card.
    Manifest,
    /// A card put onto the battlefield face down by cloak (CR 701.58a): as a manifested card, with ward {2}.
    Cloak,
    /// A card a permanent exiled face down with hideaway (CR 702.75a): it stays in exile with its own characteristics, and
    /// only its owner and the player who controls the permanent may look at it. The link is lost when the permanent leaves.
    Hideaway {
        /// The permanent that hid it.
        by: ObjectRef,
    },
    /// A card an effect exiled face down: it stays in exile with its own characteristics and only the player who exiled it
    /// may look at it, whatever becomes of the effect's source.
    Held {
        /// The source of the effect.
        by: ObjectRef,
        /// The player who exiled it.
        looker: PlayerId,
    },
    /// A card an effect exiled face down that no player may look at (CR 406.3): it keeps its own characteristics, and only
    /// a rule that grants a look shows it.
    Sealed {
        /// The source of the effect.
        by: ObjectRef,
    },
    /// A card of an Attraction deck (CR 717.2), face down in its owner's command zone: it keeps its own characteristics
    /// and no player may look at it until it is opened.
    Attraction,
    /// A card of a Contraption deck, face down in its owner's command zone: it keeps its own characteristics and no
    /// player may look at it until it is assembled.
    Contraption,
    /// A card an effect put onto the battlefield face down with the characteristics it lists (CR 708.2,
    /// `GameObject::r6008_listed`): only its controller may look at it.
    R6008Listed,
    /// A spell cast face down as a 2/2 creature by an effect (`CastWay::R6008FaceDown`), and the permanent it becomes: as a
    /// morph, and turned face up before it assigns or deals damage, is dealt damage or becomes tapped.
    R6008Masked,
}

/// The characteristics an effect listed for a face-down permanent (CR 708.2) and the name it noted on it.
#[derive(Debug, Clone)]
pub struct R6008Listing {
    definition: Arc<CardDefinition>,
    fingerprint: u64,
    noted: Option<String>,
}

impl R6008Listing {
    /// The listing of these characteristics, with the name noted when there is one.
    pub(crate) fn new(definition: Arc<CardDefinition>, noted: Option<String>) -> Self {
        R6008Listing {
            fingerprint: stable_hash(&*definition),
            definition,
            noted,
        }
    }

    /// The characteristics, which are the permanent's copiable values.
    pub fn definition(&self) -> &CardDefinition {
        &self.definition
    }

    /// The name noted on the permanent, which a copy of it does not know.
    pub fn noted(&self) -> Option<&str> {
        self.noted.as_deref()
    }
}

impl PartialEq for R6008Listing {
    fn eq(&self, other: &Self) -> bool {
        self.fingerprint == other.fingerprint && self.noted == other.noted
    }
}

impl Eq for R6008Listing {}

impl Hash for R6008Listing {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.fingerprint.hash(state);
        self.noted.hash(state);
    }
}

impl FaceDown {
    /// Whether `viewer` may look at an object of `owner` under the control of `controller` that lies face down this way: the
    /// owner of a foretold or hidden card, the controller of a face-down spell or permanent (CR 708.3). The player who
    /// controls the permanent that hid a card also looks at it: `GameState::may_look_as` adds that.
    pub fn may_look(self, owner: PlayerId, controller: PlayerId, viewer: PlayerId) -> bool {
        match self {
            FaceDown::Foretold { .. } | FaceDown::Hideaway { .. } => owner == viewer,
            FaceDown::Held { looker, .. } => looker == viewer,
            FaceDown::Sealed { .. } | FaceDown::Attraction | FaceDown::Contraption => false,
            FaceDown::Morph
            | FaceDown::Disguise
            | FaceDown::Manifest
            | FaceDown::Cloak
            | FaceDown::R6701Horror
            | FaceDown::R6008Listed
            | FaceDown::R6008Masked => controller == viewer,
        }
    }
}

/// The designations of a permanent: marks the rules put on it that it keeps only while it stays on the battlefield.
// Independent marks of the rules, not the states of one machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Designations {
    /// It has become monstrous (CR 701.37).
    pub(crate) monstrous: bool,
    /// It has become renowned (CR 702.112).
    pub(crate) renowned: bool,
    /// It is prepared: its controller may cast a copy of its spell face.
    pub(crate) prepared: bool,
    /// It is suspected (CR 701.60): it has menace and can't block.
    pub(crate) suspected: bool,
    /// It is a solved Case (CR 719.3): its "Solved" abilities work.
    pub(crate) solved: bool,
    /// It is harnessed: its ∞ ability works.
    pub(crate) harnessed: bool,
    /// The turns it last attacked, blocked and became blocked in (0 for never), as this object.
    pub(crate) fought: [u32; 3],
    /// The level a Class has reached (CR 716.2); 0 until a level ability resolves, which reads as level 1.
    pub(crate) level: u32,
    /// How many permanents it devoured as it entered (CR 702.82).
    pub(crate) devoured: u32,
    /// Whether it has dealt damage, then combat damage, since it entered the battlefield, as this object.
    pub(crate) dealt: [bool; 2],
    /// The sector of space sculptor it is in (`p170a_sectors`); not copiable, and kept when its control changes.
    pub(crate) sector: Option<crate::p170a_sectors::Sector>,
    /// The sprocket an assembled Contraption is on, 1 to 3 (`p170b_contraptions`); kept when its control changes.
    pub(crate) sprocket: Option<u8>,
}

/// How a permanent is phased out (CR 702.26): who controlled it when it phased out, which is who it phases in for, and
/// whether it phased out with the permanent it is attached to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Phasing {
    /// The player who controlled it when it phased out; it phases in during that player's untap step.
    pub controller: PlayerId,
    /// It phased out because the permanent it is attached to did (CR 702.26g), so it phases in with that permanent.
    pub indirect: bool,
    /// It phases in when this permanent leaves the battlefield (CR 610.3 by analogy), and not in an untap step.
    pub until: Option<ObjectRef>,
    /// It phases in tapped.
    pub tapped: bool,
    /// It phases in when this player rolls this number or less to visit their Attractions, and not in an untap step.
    pub r112_visit: Option<(PlayerId, u32)>,
}

/// Whether a permanent is phased out. A phased-in permanent adds nothing to the hash of the game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PhasedState(pub(crate) Option<Phasing>);

impl Hash for PhasedState {
    fn hash<H: Hasher>(&self, state: &mut H) {
        if let Some(phasing) = &self.0 {
            phasing.hash(state);
        }
    }
}

/// State that only exists while an object is on the battlefield.
// Each flag is an independent fact of the permanent (tapped, a secret choice, ...), not a state machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PermanentState {
    pub(crate) tapped: bool,
    /// The designations it has been given, which it keeps while it stays on the battlefield.
    pub(crate) designations: Designations,
    pub(crate) damage: u32,
    /// The damage marked on it from each source, which a creature destroyed only by one source's lethal damage reads.
    pub(crate) damage_by: BTreeMap<ObjectId, u32>,
    pub(crate) deathtouched: bool,
    pub(crate) summoning_sick: bool,
    /// The player whose turn began with it new to them: it had not been under their control since their previous turn
    /// began. Echo reads it in the upkeep (CR 702.30a), after the turn has cleared `summoning_sick`.
    pub(crate) new_to: Option<PlayerId>,
    pub(crate) counters: BTreeMap<CounterKind, u32>,
    /// The timestamp each kind of keyword counter on it has held since the first of the kind was put on (CR 122.1b, 613.7): an
    /// effect that takes the abilities away leaves the keyword of a counter put on after it.
    pub(crate) keyword_stamps: BTreeMap<CounterKind, u64>,
    pub(crate) attached_to: Option<ObjectRef>,
    /// The player it is attached to (an Aura that enchants a player, CR 303.4); never set together with `attached_to`.
    pub(crate) attached_player: Option<PlayerId>,
    pub(crate) timestamp: u64,
    pub(crate) observed: Option<PlayerId>,
    pub(crate) chosen: Option<Chosen>,
    /// Whether `chosen` was chosen secretly and is not yet revealed (CR 706): the other players do not see it.
    pub(crate) r110_secret: bool,
    /// The optional costs paid as the spell was cast, by index, a repeatable cost once for each payment.
    pub(crate) paid: Vec<usize>,
    /// The alternative cost the spell was cast for.
    pub(crate) way: Option<CastWay>,
    /// The X the spell was cast with, which its enters triggers and replacements read (CR 107.3m); the permanent
    /// itself has X = 0.
    pub(crate) x: Option<u32>,
    /// The face of a card with several faces the permanent is (a modal double-faced card played as its back face).
    pub(crate) face: Option<u8>,
    /// The mana spent to cast the spell, which its enters triggers read (CR 601.2h).
    pub(crate) spent: Vec<ManaType>,
    /// The sources of that mana.
    pub(crate) spent_from: Arc<[mtg_cards::spend::SpentFrom]>,
    /// The creatures that convoked the spell, which its enters triggers read (CR 702.51).
    pub(crate) convoked: Vec<ObjectRef>,
    /// The cards exiled with the delve of its spell, as they are in exile (CR 702.66).
    pub(crate) delved: Vec<ObjectRef>,
    /// The cards exiled to pay the craft cost of the ability that returned it, as they are in exile (CR 702.167c).
    pub(crate) r6702_crafted: Vec<ObjectRef>,
    /// The copy effect that makes the permanent a copy of another object (CR 707): its copiable values replace the card's.
    pub(crate) copy: Option<CopyEffect>,
    /// The cards the permanent is made of once a mutating creature spell has merged with it (CR 729).
    pub(crate) merged: Option<Merged>,
    /// Set while the permanent is phased out (CR 702.26); it keeps everything else it had.
    pub(crate) phased: PhasedState,
    /// The players who exerted it, whose next untap step it skips (CR 701.43c).
    pub(crate) exerted: crate::w11a_exert::W11aExerted,
    /// The creature it is paired with (CR 702.95); `GameState::partner_of` says whether that pair still holds.
    pub(crate) paired: crate::soulbond::Pairing,
    /// Which doors of a Room are unlocked (CR 709.5); nothing for any other permanent.
    pub(crate) doors: crate::dk1c5_rooms::Doors,
}

impl PermanentState {
    /// The state of a permanent as it enters the battlefield with the timestamp its static abilities carry.
    pub(crate) fn entering(
        timestamp: u64,
        paid: Vec<usize>,
        way: Option<CastWay>,
        x: Option<u32>,
        face: Option<u8>,
        spent: Vec<ManaType>,
        spent_from: Arc<[mtg_cards::spend::SpentFrom]>,
    ) -> Self {
        PermanentState {
            tapped: false,
            designations: Designations::default(),
            damage: 0,
            deathtouched: false,
            damage_by: BTreeMap::new(),
            summoning_sick: true,
            new_to: None,
            counters: BTreeMap::new(),
            keyword_stamps: BTreeMap::new(),
            attached_to: None,
            attached_player: None,
            timestamp,
            observed: None,
            chosen: None,
            r110_secret: false,
            paid,
            way,
            x,
            face,
            spent,
            spent_from,
            convoked: Vec::new(),
            delved: Vec::new(),
            r6702_crafted: Vec::new(),
            copy: None,
            merged: None,
            phased: PhasedState::default(),
            exerted: crate::w11a_exert::W11aExerted::default(),
            paired: crate::soulbond::Pairing::default(),
            doors: crate::dk1c5_rooms::Doors::default(),
        }
    }

    /// The creature the permanent was paired with, named as it was when paired (soulbond, CR 702.95); `GameState::partner_of`
    /// says whether that pair still holds.
    pub const fn paired_with(&self) -> Option<ObjectRef> {
        self.paired.0
    }

    /// The players who exerted the permanent and whose next untap step it skips (CR 701.43c).
    pub fn exerted(&self) -> &[PlayerId] {
        self.exerted.players()
    }

    /// How the permanent is phased out, or `None` while it is phased in (CR 702.26).
    pub const fn phasing(&self) -> Option<Phasing> {
        self.phased.0
    }

    /// The cards the permanent is made of, when a mutating creature spell merged with it (CR 729).
    pub const fn merged(&self) -> Option<&Merged> {
        self.merged.as_ref()
    }

    /// The copy effect the permanent is under, if it is a copy of another object (CR 707).
    pub const fn copy(&self) -> Option<&CopyEffect> {
        self.copy.as_ref()
    }

    /// The X the spell that became the permanent was cast with; its enters triggers and replacements read it (CR 107.3m).
    pub const fn x(&self) -> Option<u32> {
        self.x
    }

    /// The optional costs (kicker) paid as the spell that became the permanent was cast, by index, a repeatable cost
    /// once for each payment; its abilities read them.
    pub fn paid(&self) -> &[usize] {
        &self.paid
    }

    /// What its controller chose as it entered, if it asked for a choice.
    pub const fn chosen(&self) -> Option<&Chosen> {
        self.chosen.as_ref()
    }

    /// Whether its choice was made secretly and is not yet revealed.
    pub const fn r110_secret(&self) -> bool {
        self.r110_secret
    }

    /// Whether the permanent is tapped.
    pub const fn tapped(&self) -> bool {
        self.tapped
    }

    /// How many permanents it devoured as it entered (CR 702.82); a permanent that leaves the battlefield is a new
    /// object that devoured none.
    pub const fn devoured(&self) -> u32 {
        self.designations.devoured
    }

    /// Whether the permanent has become monstrous (CR 701.37); a permanent that leaves the battlefield is a new
    /// object and is not.
    pub const fn monstrous(&self) -> bool {
        self.designations.monstrous
    }

    /// Whether the permanent has become renowned (CR 702.112); a permanent that leaves the battlefield is a new object
    /// and is not.
    pub const fn renowned(&self) -> bool {
        self.designations.renowned
    }

    /// Whether the permanent is prepared; a permanent that leaves the battlefield is a new object and is not.
    pub const fn prepared(&self) -> bool {
        self.designations.prepared
    }

    /// Whether the permanent is suspected (CR 701.60); a permanent that leaves the battlefield is a new object and is not.
    pub const fn suspected(&self) -> bool {
        self.designations.suspected
    }

    /// The sector of space sculptor the permanent is in (`p170a_sectors`); a permanent that leaves the battlefield is a
    /// new object and is in none.
    pub const fn sector(&self) -> Option<crate::p170a_sectors::Sector> {
        self.designations.sector
    }

    /// The sprocket the permanent is on (`p170b_contraptions`); a permanent that leaves the battlefield is a new object
    /// and is on none.
    pub const fn sprocket(&self) -> Option<u8> {
        self.designations.sprocket
    }

    /// Whether the permanent is a solved Case (CR 719.3); a permanent that leaves the battlefield is a new object and is
    /// not.
    pub const fn solved(&self) -> bool {
        self.designations.solved
    }

    /// The turns the permanent last attacked, blocked and became blocked in, as this object (0 for never).
    pub const fn fought(&self) -> [u32; 3] {
        self.designations.fought
    }

    /// Whether the permanent is harnessed; a permanent that leaves the battlefield is a new object and is not.
    pub const fn harnessed(&self) -> bool {
        self.designations.harnessed
    }

    /// The level of a Class (CR 716.2): 1 as it enters, higher once its level abilities resolve; a permanent that
    /// leaves the battlefield is a new object and starts again at 1. Only a Class has abilities that read it.
    pub const fn level(&self) -> u32 {
        if self.designations.level == 0 {
            1
        } else {
            self.designations.level
        }
    }

    /// Damage marked on the permanent this turn (tracked apart from toughness).
    pub const fn damage(&self) -> u32 {
        self.damage
    }

    /// The most damage one source has marked on the permanent.
    pub fn r109_most_from_one_source(&self) -> u32 {
        self.damage_by.values().copied().max().unwrap_or(0)
    }

    /// Whether a source with deathtouch dealt it damage this turn (CR 704.5h).
    pub const fn deathtouched(&self) -> bool {
        self.deathtouched
    }

    /// Whether the controller has not yet controlled it since their turn began.
    pub const fn summoning_sick(&self) -> bool {
        self.summoning_sick
    }

    /// Whether it was new to `player` when their current turn began: it had not been under their control since their
    /// previous turn began. What echo asks in the upkeep.
    pub fn is_new_to(&self, player: PlayerId) -> bool {
        self.new_to == Some(player)
    }

    /// The counters on the permanent, by kind in a fixed order; a kind it has none of is not listed.
    pub fn counters(&self) -> impl Iterator<Item = (&CounterKind, u32)> {
        self.counters.iter().map(|(kind, count)| (kind, *count))
    }

    /// How many counters of `kind` are on the permanent.
    pub fn counters_of(&self, kind: &CounterKind) -> u32 {
        self.counters.get(kind).copied().unwrap_or(0)
    }

    /// The time the permanent entered the battlefield: the timestamp of its static abilities (CR 613.7).
    pub const fn timestamp(&self) -> u64 {
        self.timestamp
    }

    /// Whether summoning sickness holds it back for `controller`: it has not been under their control since their turn
    /// began, because it entered since, or because it was under another player's control when it last was.
    pub fn sick_for(&self, controller: PlayerId) -> bool {
        self.summoning_sick || self.observed.is_some_and(|seen| seen != controller)
    }

    /// The permanent it is attached to, named as it was when attached (an Aura or Equipment); `GameState::host_of` says whether that is still so.
    pub const fn attached_to(&self) -> Option<ObjectRef> {
        self.attached_to
    }

    /// The player it is attached to (an Aura that enchants a player); `GameState::player_host_of` says whether they are still in the game.
    pub const fn attached_player(&self) -> Option<PlayerId> {
        self.attached_player
    }
}

/// A card, token or ability in the game with its current zone, controller and permanent state.
#[derive(Debug, Clone)]
pub struct GameObject {
    pub(crate) id: ObjectId,
    pub(crate) owner: PlayerId,
    pub(crate) controller: PlayerId,
    pub(crate) def: Arc<CardDefinition>,
    pub(crate) def_fingerprint: u64,
    /// What the abilities its card prints can do away from the battlefield, read from `def` as the object is made.
    pub(crate) facts: crate::card_facts::CardFacts,
    pub(crate) base_types: CardTypes,
    pub(crate) zone: Zone,
    pub(crate) permanent: Option<PermanentState>,
    pub(crate) counter: u32,
    /// The counters on a card in exile (the time counters of a suspended card); a zone change clears them.
    pub(crate) card_counters: BTreeMap<CounterKind, u32>,
    /// Why the object lies face down, or `None` when it lies face up.
    pub(crate) face_down: Option<FaceDown>,
    /// The characteristics an effect listed for it while it lies face down as `FaceDown::R6008Listed`; cleared with it.
    pub(crate) r6008_listed: Option<Arc<R6008Listing>>,
    /// The player who may cast the card from exile as the permanent card of an Adventure it was exiled "on" (CR 715.4); a zone change clears it.
    pub(crate) adventure: Option<PlayerId>,
    /// The number of the turn the card was plotted in (CR 702.170), while it lies face up in exile; a zone change clears it.
    pub(crate) plotted: Option<u32>,
    /// The foretell cost the card had as it was foretold, while it lies foretold in exile: a cost a static ability gave
    /// it in its owner's hand stays its foretell cost (CR 702.143a), one for each face it can be cast as, since it may
    /// be read off that face's mana cost (CR 709.3a); a zone change clears them.
    pub(crate) r110_foretell_cost: Vec<(Option<u8>, mtg_cards::cost::Cost)>,
    /// The permanent a card in exile waits for: it returns to the battlefield once that permanent has left it
    /// (CR 610.3); a zone change clears it.
    pub(crate) exiled_until: Option<ObjectRef>,
    /// The controller of the spell or ability that exiled a card, while it lies in exile; left out of the hash, for few
    /// cards ask.
    pub(crate) exiled_by: Option<PlayerId>,
    /// Who cast a spell, or the spell a permanent was, that another player took over on the stack: its controller again
    /// once that player has left the game (CR 110.2b, 800.4a); left out of the hash, and cleared as it leaves play.
    pub(crate) default_controller: Option<PlayerId>,
    /// The timestamp a card with a static ability that works away from the battlefield got as it entered its zone
    /// (CR 613.7d), 0 for any other.
    pub(crate) stamp: u64,
    /// The hand a card waiting in exile came from: it returns to its owner's hand rather than the battlefield
    /// (CR 610.3c); a zone change clears it.
    pub(crate) exiled_from_hand: Option<Zone>,
    /// The player whose opponents' becoming the monarch returns a card in exile (Palace Jailer), and whether one has since
    /// it was exiled; a zone change clears it.
    pub(crate) monarch_wait: Option<(PlayerId, bool)>,
    /// The creature a card in exile is encoded on (cipher, CR 702.99); a zone change of the card clears it, and a creature
    /// that has left the battlefield is another object, so the link ends with it.
    pub(crate) encoded_on: Option<ObjectRef>,
    /// The creature a card in exile haunts (CR 702.55), as it was when the card was exiled; a zone change of the card
    /// clears it.
    pub(crate) haunting: Option<ObjectRef>,
    /// The spell a card in exile was, kept by `Effect::R707ExileSpell` for `Effect::R707PutBack` (CR 707.10): its choices and
    /// the player who controlled it; a zone change clears it.
    pub(crate) r707_kept: Option<Box<(Choices, PlayerId)>>,
    /// The spell was cast from its caster's own hand (rebound reads it); a zone change clears it.
    pub(crate) cast_from_hand: bool,
    /// The spell was cast from a graveyard (aftermath reads it); a zone change clears it.
    pub(crate) cast_from_graveyard: bool,
    /// The kind of zone the spell was cast from and the player who cast it; it stays with the permanent the spell becomes and
    /// a zone change from anywhere else clears it.
    pub(crate) cast: Option<(mtg_cards::refs::ZoneKind, PlayerId)>,
    /// The spell was cast at a time its caster couldn't have cast a sorcery (`Condition::CastOffSorceryTiming`); it stays
    /// with the permanent the spell becomes as `cast` does.
    pub(crate) off_sorcery_timing: bool,
    /// The conditions of the card asked "as you cast this spell" (`Condition::AsCast`) that held as it was cast; it stays
    /// with the permanent the spell becomes as `cast` does.
    pub(crate) held_as_cast: Vec<mtg_cards::value::Condition>,
    /// The amounts of the card counted "as you cast this spell" (`Amount::CountedAsCast`) with what each counted then; it
    /// stays with the permanent the spell becomes as `cast` does.
    pub(crate) counted_as_cast: Vec<(mtg_cards::value::Amount, i64)>,
    /// What the spell gets from the permission it was cast through ("If you cast a spell this way, ..."); it stays with
    /// the permanent the spell becomes as `cast` does.
    pub(crate) cast_riders: Vec<mtg_cards::modify::CastRider>,
    pub(crate) kind: ObjectKind,
    pub(crate) choices: Choices,
    pub(crate) ability: Option<Box<AbilityObject>>,
    /// The spell or ability on the stack this one is a copy of (CR 707.10).
    pub(crate) stack_copy: Option<ObjectRef>,
    /// The permanents a spell or ability on the stack targets "for each opponent", each with the player it was chosen for
    /// (`rf1a_aimed`); a zone change clears it.
    pub(crate) aimed_for: Vec<(ObjectRef, PlayerId)>,
}

/// The prototype form a card prints (CR 718.3): its mana cost, power and toughness.
pub(crate) fn prototype_form(card: &CardDefinition) -> Option<(&ManaCost, i32, i32)> {
    crate::ability_reader::printed_rules(card).find_map(|rule| match &**rule {
        Ability::Keyword(Keyword::Prototype {
            cost,
            power,
            toughness,
        }) => cost.0.iter().find_map(|part| match part {
            CostItem::Mana(mana) => Some((mana.rest(), *power, *toughness)),
            _ => None,
        }),
        _ => None,
    })
}

/// The copiable values of a card cast with its prototype: the prototype's mana cost, power and toughness in place of the
/// printed ones (CR 718.3c). Colors follow the cost unless an indicator sets them.
pub(crate) fn with_prototype_values(mut values: CardDefinition) -> CardDefinition {
    if let Some((cost, power, toughness)) = prototype_form(&values) {
        let cost = cost.clone();
        values.mana_cost = Some(cost);
        values.power = Some(power);
        values.toughness = Some(toughness);
    }
    values
}

impl GameObject {
    pub(crate) fn new(id: ObjectId, owner: PlayerId, def: Arc<CardDefinition>, zone: Zone) -> Self {
        GameObject {
            id,
            owner,
            controller: owner,
            def_fingerprint: stable_hash(&*def),
            facts: crate::card_facts::CardFacts::of(&def),
            base_types: def.type_set(),
            def,
            zone,
            permanent: None,
            counter: 0,
            card_counters: BTreeMap::new(),
            face_down: None,
            r6008_listed: None,
            adventure: None,
            plotted: None,
            r110_foretell_cost: Vec::new(),
            exiled_until: None,
            exiled_from_hand: None,
            exiled_by: None,
            default_controller: None,
            stamp: 0,
            encoded_on: None,
            haunting: None,
            r707_kept: None,
            monarch_wait: None,
            cast_from_hand: false,
            cast_from_graveyard: false,
            off_sorcery_timing: false,
            held_as_cast: Vec::new(),
            counted_as_cast: Vec::new(),
            cast_riders: Vec::new(),
            cast: None,
            kind: ObjectKind::Card,
            choices: Choices::default(),
            ability: None,
            stack_copy: None,
            aimed_for: Vec::new(),
        }
    }

    /// An ability on top of the stack; it is named after its source and has no characteristics of its own.
    pub(crate) fn on_stack(
        id: ObjectId,
        controller: PlayerId,
        source: &GameObject,
        mut choices: Choices,
        ability: AbilityObject,
    ) -> Self {
        // Its source was in use as this face when the ability went on the stack, and the ability reads its name and types from it.
        choices.face = source.face();
        GameObject {
            id,
            owner: controller,
            controller,
            def: Arc::clone(&source.def),
            def_fingerprint: source.def_fingerprint,
            facts: source.facts,
            base_types: CardTypes::default(),
            zone: Zone::Stack,
            permanent: None,
            counter: 0,
            card_counters: BTreeMap::new(),
            face_down: None,
            r6008_listed: None,
            adventure: None,
            plotted: None,
            r110_foretell_cost: Vec::new(),
            exiled_until: None,
            exiled_from_hand: None,
            exiled_by: None,
            default_controller: None,
            stamp: 0,
            encoded_on: None,
            haunting: None,
            r707_kept: None,
            monarch_wait: None,
            cast_from_hand: false,
            cast_from_graveyard: false,
            off_sorcery_timing: false,
            held_as_cast: Vec::new(),
            counted_as_cast: Vec::new(),
            cast_riders: Vec::new(),
            cast: None,
            kind: ObjectKind::Ability,
            choices,
            ability: Some(Box::new(ability)),
            stack_copy: None,
            aimed_for: Vec::new(),
        }
    }

    /// The object's id.
    pub const fn id(&self) -> ObjectId {
        self.id
    }

    /// The object's id and zone-change counter, for a reference that outlives a zone change.
    pub const fn reference(&self) -> ObjectRef {
        ObjectRef {
            id: self.id,
            counter: self.counter,
        }
    }

    /// How many times the object has changed zones: after a change it is a new object (CR 400.7).
    pub const fn counter(&self) -> u32 {
        self.counter
    }

    /// Whether this is a card, a token or an ability.
    pub const fn kind(&self) -> ObjectKind {
        self.kind
    }

    /// Whether the object is a token to the rules and effects: a merged permanent is what its topmost card or token is,
    /// whatever it was before (CR 731.2d).
    pub fn is_token(&self) -> bool {
        match self.merged() {
            Some(merged) => merged.top().is_token(),
            None => self.kind == ObjectKind::Token,
        }
    }

    /// What was announced for the spell or ability while it is on the stack; empty elsewhere.
    pub const fn choices(&self) -> &Choices {
        &self.choices
    }

    /// The optional costs paid as this card was cast, by index: what the spell announced while it is on the stack and
    /// what the permanent remembers after; none elsewhere.
    pub fn paid_costs(&self) -> &[usize] {
        match &self.permanent {
            Some(permanent) => permanent.paid(),
            None if self.kind != ObjectKind::Ability && self.zone == Zone::Stack => {
                &self.choices.optional_costs
            }
            None => &[],
        }
    }

    /// The alternative cost this card was cast for: what the spell announced while it is on the stack and what the
    /// permanent remembers after; none elsewhere.
    pub fn cast_way(&self) -> Option<CastWay> {
        match &self.permanent {
            Some(permanent) => permanent.way,
            // A card in another zone holds a way only in a trial of a cast (`ways::as_cast`).
            None if self.kind != ObjectKind::Ability => self.choices.way,
            None => None,
        }
    }

    /// The mana spent to cast this card: what the spell paid while it is on the stack and what the permanent remembers
    /// after; none elsewhere (CR 601.2h).
    pub fn mana_spent(&self) -> &[ManaType] {
        match &self.permanent {
            Some(permanent) => &permanent.spent,
            None if self.kind != ObjectKind::Ability && self.zone == Zone::Stack => {
                self.choices.spent()
            }
            None => &[],
        }
    }

    /// [`GameObject::mana_spent_from`], shared.
    pub(crate) fn shared_spent_from(&self) -> Arc<[mtg_cards::spend::SpentFrom]> {
        match &self.permanent {
            Some(permanent) => Arc::clone(&permanent.spent_from),
            None if self.kind != ObjectKind::Ability && self.zone == Zone::Stack => {
                self.choices.shared_spent_from()
            }
            None => Arc::default(),
        }
    }

    /// The sources of the mana spent to cast this card, kept as [`GameObject::mana_spent`] is.
    pub fn mana_spent_from(&self) -> &[mtg_cards::spend::SpentFrom] {
        match &self.permanent {
            Some(permanent) => &permanent.spent_from,
            None if self.kind != ObjectKind::Ability && self.zone == Zone::Stack => {
                self.choices.spent_from()
            }
            None => &[],
        }
    }

    /// The cards exiled with the delve of this card's spell, as they are in exile (CR 702.66).
    pub fn delved(&self) -> &[ObjectRef] {
        match &self.permanent {
            Some(permanent) => &permanent.delved,
            None if self.kind != ObjectKind::Ability && self.zone == Zone::Stack => {
                self.choices.delved()
            }
            None => &[],
        }
    }

    /// The creatures that convoked this card's spell, kept as [`GameObject::mana_spent`] keeps the mana (CR 702.51).
    pub fn convoked(&self) -> &[ObjectRef] {
        match &self.permanent {
            Some(permanent) => &permanent.convoked,
            None if self.kind != ObjectKind::Ability && self.zone == Zone::Stack => {
                self.choices.convoked()
            }
            None => &[],
        }
    }

    /// The X this card was cast with: what the spell announced while it is on the stack and what the permanent
    /// remembers after; none elsewhere, where X is 0 (CR 107.3g, 202.3e).
    pub fn announced_x(&self) -> Option<u32> {
        match &self.permanent {
            Some(permanent) => permanent.x(),
            None if self.kind != ObjectKind::Ability && self.zone == Zone::Stack => self.choices.x,
            None => None,
        }
    }

    /// The spell or ability on the stack this object is a copy of, as it was when copied (CR 707.10); none for anything else.
    pub const fn copied_from(&self) -> Option<ObjectRef> {
        self.stack_copy
    }

    /// Whether this is a copy of a card that lies in exile, made to be cast (CR 707.12): a token card there, which a
    /// player may cast like the card and which ceases to exist anywhere but on the stack (CR 704.5e).
    pub fn is_card_copy(&self) -> bool {
        self.kind == ObjectKind::Token && self.zone == Zone::Exile && self.stack_copy.is_some()
    }

    /// Whether this is a copy of a spell on the stack: a spell that is no card, and ceases to exist when it leaves the stack (CR 707.10).
    pub fn is_spell_copy(&self) -> bool {
        self.kind == ObjectKind::Token && self.zone == Zone::Stack
    }

    /// The ability this object is, if it is one on the stack.
    pub fn ability(&self) -> Option<&AbilityObject> {
        self.ability.as_deref()
    }

    /// The player who owns the card.
    pub const fn owner(&self) -> PlayerId {
        self.owner
    }

    /// The player who controls it (the owner unless on the battlefield or stack).
    pub const fn controller(&self) -> PlayerId {
        self.controller
    }

    /// The printed definition of the object: the face it is in use as (`face`), else the card as a whole.
    pub fn card(&self) -> &CardDefinition {
        // The face-down characteristics stand over a copy effect's values and those of merged cards (CR 708.10).
        if let Some(shown) = self.face_down_shown() {
            return shown;
        }
        if let Some(copy) = self.copy_effect() {
            // A copy of a Room has doors of its own (CR 709.5a, 707.2).
            let shown = self.half_of(copy.shown());
            return self
                .permanent
                .as_ref()
                .and_then(|permanent| permanent.doors.card(shown))
                .unwrap_or(shown);
        }
        if let Some(merged) = self.merged() {
            return merged.definition();
        }
        if let Some(room) = self
            .permanent
            .as_ref()
            .and_then(|permanent| permanent.doors.card(&self.def))
        {
            return room;
        }
        match self.face() {
            Some(face) => self.def.face(face),
            None => &self.def,
        }
    }

    /// Whether the permanent is flipped, a status it keeps whatever it becomes a copy of (CR 110.5, 710.4).
    fn flipped(&self) -> bool {
        self.permanent
            .as_ref()
            .is_some_and(|permanent| permanent.face == Some(1))
            && !self.turns_over()
    }

    /// Whether the object is a double-faced card, whose second face is its back and no bottom half.
    pub(crate) fn turns_over(&self) -> bool {
        self.def.turns_over()
    }

    /// The part of the copied values `shown` in use: the bottom half of a flip card while the permanent is flipped, and the
    /// face that is up of a token that is a copy of a double-faced permanent (CR 707.8a).
    fn half_of<'a>(&self, shown: &'a CardDefinition) -> &'a CardDefinition {
        match shown.layout {
            Layout::Flip if self.flipped() => shown.face(1),
            Layout::Transform | Layout::ModalDfc => shown.face(self.face().unwrap_or(0)),
            _ => shown,
        }
    }

    /// The prototype form of a card cast for its prototype cost (CR 718.3): its mana cost, power and toughness, which the
    /// spell and the permanent have in place of the printed ones. A copy has the form of the card it copies.
    pub fn prototype(&self) -> Option<(&ManaCost, i32, i32)> {
        if self.cast_way() != Some(CastWay::Prototype) {
            return None;
        }
        prototype_form(self.card())
    }

    /// The mana cost of the face in use: the prototype cost for a prototyped spell or permanent.
    pub fn mana_cost(&self) -> Option<&ManaCost> {
        match self.prototype() {
            Some((cost, _, _)) => Some(cost),
            None => self.card().mana_cost.as_ref(),
        }
    }

    /// The printed mana value of the face in use, without the X of a spell on the stack. A transforming double-faced
    /// permanent with its back face up has the mana value of its front face (CR 712.8e); a copy of that face has the
    /// back face's own, which is 0 (CR 707.8).
    pub fn mana_value(&self) -> u32 {
        if let Some((cost, _, _)) = self.prototype() {
            return cost.mana_value();
        }
        if self.copy_effect().is_none()
            && let Some(total) = self.merged().and_then(Merged::melded_mana_value)
        {
            return total;
        }
        let whole = self.whole_card();
        if whole.layout == Layout::Transform && self.face().is_some() {
            whole.mana_value()
        } else {
            self.card().mana_value()
        }
    }

    /// The whole card, with every face it has, whichever one is in use.
    pub fn whole_card(&self) -> &CardDefinition {
        match (self.copy_effect(), self.merged()) {
            (Some(copy), _) => copy.shown(),
            (None, Some(merged)) => merged.definition(),
            (None, None) => &self.def,
        }
    }

    /// The card (or token) the permanent is, whatever it copies: of a merged permanent the topmost.
    pub fn own_card(&self) -> &CardDefinition {
        match self.merged() {
            Some(merged) => merged.top().printed(),
            None => &self.def,
        }
    }

    /// The card the costs paid for the object were read from: the one it was cast as, whatever the permanent became a copy
    /// of since.
    pub(crate) fn cast_card(&self) -> &CardDefinition {
        if self.copy_effect().is_none() {
            return self.card();
        }
        let own = self.own_card();
        self.face().map_or(own, |face| own.face(face))
    }

    /// The cards the object is made of, when it is a permanent a mutating creature spell merged with (CR 729).
    pub fn merged(&self) -> Option<&Merged> {
        self.permanent.as_ref().and_then(PermanentState::merged)
    }

    /// The copy effect the object is under, if it is a permanent that is a copy of another object (CR 707).
    pub fn copy_effect(&self) -> Option<&CopyEffect> {
        self.permanent.as_ref().and_then(PermanentState::copy)
    }

    /// The face of a card with several faces the object is in use as: the one chosen while it is a spell on the stack
    /// and a permanent, none elsewhere, where the card is its front face (or both halves of a split card).
    pub fn face(&self) -> Option<u8> {
        // Only a spell on the stack, an ability and a trial of a cast (`GameState::with_face`) hold a face in their choices.
        match &self.permanent {
            Some(permanent) => permanent.face,
            None => self.choices.face,
        }
    }

    /// Whether the spell was cast from its owner's hand.
    pub const fn cast_from_hand(&self) -> bool {
        self.cast_from_hand
    }

    /// Forgets how the spell was cast; the permanent a spell becomes keeps who cast it and from where.
    pub(crate) fn forget_cast(&mut self, from: crate::zones::Zone, to: crate::zones::Zone) {
        self.cast_from_hand = false;
        self.cast_from_graveyard = false;
        if !(from == crate::zones::Zone::Stack && to == crate::zones::Zone::Battlefield) {
            self.cast = None;
            self.off_sorcery_timing = false;
            self.held_as_cast.clear();
            self.counted_as_cast.clear();
            self.cast_riders.clear();
        }
    }

    /// What the spell gets from the permission it was cast through, kept by the permanent it becomes.
    pub fn cast_riders(&self) -> &[mtg_cards::modify::CastRider] {
        &self.cast_riders
    }

    /// Whether `condition`, one the card asks "as you cast this spell", held as the spell was cast; kept by the permanent it
    /// becomes.
    pub fn held_as_cast(&self, condition: &mtg_cards::value::Condition) -> bool {
        self.held_as_cast.contains(condition)
    }

    /// What `amount`, one the card counts "as you cast this spell", counted as the spell was cast; kept by the permanent it
    /// becomes, `None` when it was not cast.
    pub fn counted_as_cast(&self, amount: &mtg_cards::value::Amount) -> Option<i64> {
        self.counted_as_cast
            .iter()
            .find(|(counted, _)| counted == amount)
            .map(|(_, number)| *number)
    }

    /// Whether the spell was cast at a time its caster couldn't have cast a sorcery; kept by the permanent it becomes.
    pub const fn cast_off_sorcery_timing(&self) -> bool {
        self.off_sorcery_timing
    }

    /// The kind of zone the spell was cast from and who cast it; kept by the permanent it becomes.
    pub const fn cast_record(&self) -> Option<(mtg_cards::refs::ZoneKind, PlayerId)> {
        self.cast
    }

    /// Whether the spell was cast from a graveyard.
    pub const fn cast_from_graveyard(&self) -> bool {
        self.cast_from_graveyard
    }

    /// The permanent whose leaving the battlefield returns this card from exile (CR 610.3), while it waits in exile.
    pub const fn exiled_until(&self) -> Option<ObjectRef> {
        self.exiled_until
    }

    /// The controller of the spell or ability that exiled this card, while it lies in exile (`Pred::ExiledBy`).
    pub const fn exiled_by(&self) -> Option<PlayerId> {
        self.exiled_by
    }

    /// The creature this card in exile is encoded on (cipher, CR 702.99a), as it was when the card was encoded; the link
    /// holds only while that creature is still the object it was on the battlefield (`GameState::encoded_on`).
    pub const fn encoded_on(&self) -> Option<ObjectRef> {
        self.encoded_on
    }

    /// The creature this card in exile haunts (CR 702.55), as it was when the card was exiled haunting it.
    pub const fn haunting(&self) -> Option<ObjectRef> {
        self.haunting
    }

    /// Whether a card in exile waits for an opponent of its exiler to become the monarch and one has.
    pub(crate) const fn monarch_released(&self) -> bool {
        matches!(self.monarch_wait, Some((_, true)))
    }

    /// The player who may cast the card from exile as the creature of the Adventure it was exiled on.
    pub const fn on_adventure(&self) -> Option<PlayerId> {
        self.adventure
    }

    /// The number of the turn the card was plotted in, while it lies plotted in exile (CR 702.170).
    pub const fn plotted(&self) -> Option<u32> {
        self.plotted
    }

    /// The foretell cost the face in use kept as the card was foretold, while it lies foretold in exile (CR 702.143a).
    pub fn r110_foretell_cost(&self) -> Option<&mtg_cards::cost::Cost> {
        let costs = &self.r110_foretell_cost;
        let own = costs.iter().find(|(face, _)| *face == self.face());
        own.or_else(|| costs.first()).map(|(_, cost)| cost)
    }

    /// The printed card types of the face in use (no effects applied); a bestowed Aura is no creature (CR 702.103b).
    pub fn base_types(&self) -> CardTypes {
        let printed = if let Some(shown) = self.face_down_shown() {
            shown.type_set()
        } else if let Some(copy) = self.copy_effect() {
            self.half_of(copy.shown()).type_set()
        } else if let Some(merged) = self.merged() {
            merged.definition().type_set()
        } else {
            match self.face() {
                Some(face) if self.kind != ObjectKind::Ability => self.def.face(face).type_set(),
                _ => self.base_types,
            }
        };
        if self.bestowed() {
            crate::effects::without(printed, CardType::Creature)
        } else {
            printed
        }
    }

    /// Whether the object is bestowed: a spell cast for its bestow cost, or a permanent that was and is still attached to
    /// a permanent. It is an Aura with enchant creature then and no creature; a permanent that became unattached is a
    /// creature again (CR 702.103b, 702.103e).
    pub fn bestowed(&self) -> bool {
        match &self.permanent {
            Some(permanent) => {
                permanent.way == Some(CastWay::Bestow) && permanent.attached_to.is_some()
            }
            None => self.kind != ObjectKind::Ability && self.choices.way == Some(CastWay::Bestow),
        }
    }

    /// The zone the object is in.
    pub const fn zone(&self) -> Zone {
        self.zone
    }

    /// The counters the card holds in exile, by kind.
    pub fn card_counters(&self) -> impl Iterator<Item = (&CounterKind, u32)> {
        self.card_counters
            .iter()
            .filter(|(_, count)| **count > 0)
            .map(|(kind, count)| (kind, *count))
    }

    /// How many counters of `kind` the card holds in exile (CR 702.62b: time counters of a suspended card).
    pub fn card_counters_of(&self, kind: &CounterKind) -> u32 {
        self.card_counters.get(kind).copied().unwrap_or(0)
    }

    /// Why the object lies face down, or `None` when it lies face up.
    pub const fn face_down(&self) -> Option<FaceDown> {
        self.face_down
    }

    /// The characteristics the object reads as while it lies face down (CR 708.2): those the rules give the way it lies,
    /// or those an effect listed for it; `None` for a card that keeps its own.
    fn face_down_shown(&self) -> Option<&CardDefinition> {
        match self.face_down? {
            FaceDown::R6008Listed => self.r6008_listed.as_deref().map(R6008Listing::definition),
            how => how.characteristics(),
        }
    }

    /// The characteristics and the noted name an effect listed for the face-down permanent (`FaceDown::R6008Listed`).
    pub fn r6008_listed(&self) -> Option<&R6008Listing> {
        self.r6008_listed
            .as_deref()
            .filter(|_| self.face_down == Some(FaceDown::R6008Listed))
    }

    /// Permanent state when on the battlefield.
    pub const fn permanent(&self) -> Option<&PermanentState> {
        self.permanent.as_ref()
    }
}

impl PartialEq for GameObject {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.owner == other.owner
            && self.controller == other.controller
            && self.def_fingerprint == other.def_fingerprint
            && self.zone == other.zone
            && self.permanent == other.permanent
            && self.card_counters == other.card_counters
            && self.face_down == other.face_down
            && self.r6008_listed == other.r6008_listed
            && self.adventure == other.adventure
            && self.plotted == other.plotted
            && self.r110_foretell_cost == other.r110_foretell_cost
            && self.exiled_until == other.exiled_until
            && self.exiled_from_hand == other.exiled_from_hand
            && self.exiled_by == other.exiled_by
            && self.default_controller == other.default_controller
            && self.stamp == other.stamp
            && self.encoded_on == other.encoded_on
            && self.haunting == other.haunting
            && self.r707_kept == other.r707_kept
            && self.monarch_wait == other.monarch_wait
            && self.cast_from_hand == other.cast_from_hand
            && self.cast_from_graveyard == other.cast_from_graveyard
            && self.cast == other.cast
            && self.off_sorcery_timing == other.off_sorcery_timing
            && self.held_as_cast == other.held_as_cast
            && self.counted_as_cast == other.counted_as_cast
            && self.cast_riders == other.cast_riders
            && self.counter == other.counter
            && self.kind == other.kind
            && self.choices == other.choices
            && self.ability == other.ability
            && self.stack_copy == other.stack_copy
            && self.aimed_for == other.aimed_for
    }
}

impl Eq for GameObject {}

// The definition is hashed once at creation; hashing it per state hash would dominate runtime.
impl Hash for GameObject {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
        self.owner.hash(state);
        self.controller.hash(state);
        self.def_fingerprint.hash(state);
        self.zone.hash(state);
        self.permanent.hash(state);
        self.card_counters.hash(state);
        self.face_down.hash(state);
        // Left out while it is off, so the hash of a game that lists nothing stays what it was.
        if let Some(listing) = &self.r6008_listed {
            listing.hash(state);
        }
        self.adventure.hash(state);
        self.plotted.hash(state);
        if let Some(until) = self.exiled_until {
            until.hash(state);
        }
        // Left out while it is off, so the hash of a game that foretells no card stays what it was.
        for cost in &self.r110_foretell_cost {
            stable_hash(cost).hash(state);
        }
        // Left out while it is off, so the hash of a game that exiles nothing from a hand stays what it was.
        if let Some(hand) = self.exiled_from_hand {
            hand.hash(state);
        }
        if let Some(carrier) = self.encoded_on {
            carrier.hash(state);
        }
        if let Some(haunted) = self.haunting {
            haunted.hash(state);
        }
        if let Some(kept) = &self.r707_kept {
            kept.hash(state);
        }
        if let Some(wait) = self.monarch_wait {
            wait.hash(state);
        }
        // Left out while it is off, so the hash of a game without rebound is the one it always had.
        if self.cast_from_hand {
            true.hash(state);
        }
        if self.cast_from_graveyard {
            "graveyard".hash(state);
        }
        if let Some(cast) = self.cast {
            cast.hash(state);
        }
        if self.off_sorcery_timing {
            "off sorcery timing".hash(state);
        }
        if !self.held_as_cast.is_empty() {
            self.held_as_cast.hash(state);
        }
        if !self.counted_as_cast.is_empty() {
            self.counted_as_cast.hash(state);
        }
        if !self.cast_riders.is_empty() {
            self.cast_riders.hash(state);
        }
        self.counter.hash(state);
        self.kind.hash(state);
        self.choices.hash(state);
        self.ability.hash(state);
        // Left out while there is none, so the hash of a game without copies is the one it always had.
        if let Some(copied) = self.stack_copy {
            copied.hash(state);
        }
    }
}
