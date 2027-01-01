//! Wire shapes of the per-viewer game state.
//!
//! These are the only game-state types that cross the wire. They hold no seed, RNG position or
//! library order, and an object appears only when its viewer may see which card it is.

use mtg_cards::ability::LoyaltyCost;
use mtg_cards::spend::SpendOn;
use mtg_cards::value::CounterKind;
use mtg_cards::{AbilityDef, CardIdentity, ManualClause};
use mtg_core::card::{CardType, Subtype, Supertype};
use mtg_core::color::Color;
use mtg_core::house::HouseRules;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaType};
use mtg_engine::abilities::AbilityRef;
use mtg_engine::choose::Target;
use mtg_engine::combat::AttackTarget;
use mtg_engine::companions::CompanionStage;
use mtg_engine::day_night::DayNight;
use mtg_engine::fall::Fall;
use mtg_engine::forecast::CombatForecast;
use mtg_engine::gives::GivenRule;
use mtg_engine::mana::ManaPool;
use mtg_engine::object::{Chosen, ObjectKind};
use mtg_engine::player::{LossReason, MulliganStatus};
use mtg_engine::rules::PlayerEffect;
use mtg_engine::stack_forecast::ForecastChange;
use mtg_engine::state::{GameResult, Stage};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A zone: its size is always known, its cards only when the viewer may see them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ZoneView {
    /// Number of cards in the zone.
    pub count: u32,
    /// The cards in zone order (top last), or `None` when hidden from this viewer.
    pub cards: Option<Vec<ObjectId>>,
}

/// State that only exists while an object is on the battlefield.
// Each flag is a separate public fact of the permanent.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PermanentView {
    /// Whether the permanent is tapped.
    pub tapped: bool,
    /// Damage marked on it this turn.
    pub damage: u32,
    /// Whether summoning sickness holds it back: it has not been under its controller's control since their turn began and has no haste.
    pub summoning_sick: bool,
    /// Whether the permanent is prepared: its controller may cast a copy of its spell face. A public fact of a permanent; left out
    /// while it is not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub prepared: bool,
    /// Whether the permanent is suspected (CR 701.60): it has menace and can't block. Left out while it is not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub suspected: bool,
    /// Whether the permanent is a solved Case (CR 719.3): its "Solved" abilities work. Left out while it is not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub solved: bool,
    /// Whether a player exerted the permanent and it still holds back its untap (CR 701.43). Left out while it is not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub exerted: bool,
    /// The level of a Class (CR 716.2); left out for any other permanent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub level: Option<u32>,
    /// Whether the permanent is phased out (CR 702.26): drawn ghosted; left out while it is phased in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub phased_out: bool,
    /// Which doors of a Room are unlocked (CR 709.5), in the order of its faces; left out for any other permanent. A
    /// public fact of the permanent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub doors: Option<[bool; 2]>,
    /// The sector of space sculptor the permanent is in; left out while it is in none. A public fact of the permanent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sector: Option<mtg_engine::p170a_sectors::Sector>,
    /// The sprocket, 1 to 3, an assembled Contraption is on; left out for any other permanent. A public fact of the
    /// permanent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sprocket: Option<u8>,
}

/// That a permanent is a copy of another object (CR 707): its name, types and abilities shown are the copiable values of
/// the original.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CopyView {
    /// The object it copies, while that is an object the viewer can see; left out once it has left or is hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub of: Option<ObjectId>,
    /// The name printed on the card, while it is another than the name it copies; left out for a token and a face-down permanent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub printed: Option<String>,
    /// That printed card, for a client to find its picture; left out with `printed` and for a card the game has no record of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub printed_identity: Option<CardIdentity>,
}

/// What a triggered ability on the stack triggered on, so copies of one trigger can be told apart: the players and
/// objects the event was about and how much it was.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TriggerView {
    /// The players the event was about (the player who rolled, who was dealt damage).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PlayerId>>", optional)]
    pub players: Vec<PlayerId>,
    /// The names of the objects the event was about, as they were; an object the viewer may not identify is left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub objects: Vec<String>,
    /// The players a delayed trigger keeps, which its words name only as "that player" or "its controller".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PlayerId>>", optional)]
    pub kept: Vec<PlayerId>,
    /// How much the event was: the die's result, the damage dealt, the life gained; left out for an event with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub amount: Option<u32>,
}

/// One card of a merged permanent (CR 729): the creature spells that mutated onto a creature, and the creature itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MergedCardView {
    /// The id the card has as an object of its own once the permanent leaves the battlefield.
    pub id: ObjectId,
    /// The card's name.
    pub name: String,
    /// Which printed card it is, for its picture and text; left out for a token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub identity: Option<CardIdentity>,
}

/// A loyalty ability of a planeswalker and what activating it does to the loyalty counters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LoyaltyAbilityView {
    /// Its address, which `PriorityOptions.abilities` lists while the holder of priority can activate it.
    pub ability: AbilityRef,
    /// Its cost: loyalty counters put on, removed, or neither.
    pub cost: LoyaltyCost,
}

/// What an Aura, Equipment or Fortification gives its host as the layers apply it now (public, like the host).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GivesView {
    /// The net change to the host's power; left out while 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[ts(as = "Option<i32>", optional)]
    pub power: i32,
    /// The net change to the host's toughness; left out while 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[ts(as = "Option<i32>", optional)]
    pub toughness: i32,
    /// The power and toughness it sets the host to ("is a 1/1"), when it sets them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub set: Option<(i32, i32)>,
    /// Names of the keywords it grants, such as `Flying` and `Protection from red`; left out while none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub keywords: Vec<String>,
    /// The other changes it makes (`CantAttack`, `LoseAbilities`, `UmbraArmor`, ...); left out while none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<GivenRule>>", optional)]
    pub rules: Vec<GivenRule>,
}

/// What a graveyard holds beside what cards ask it to hold: "3 of 4 card types".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PileGoalView {
    /// What is counted: "cards", "card types", "instant or sorcery cards".
    pub what: String,
    /// How many there are now.
    pub have: u32,
    /// How many the cards ask for.
    pub need: u32,
    /// The cards that ask, each one the viewer may identify.
    pub cards: Vec<ObjectId>,
}

/// One effect on a player with an object that brings it, for the player's pod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlayerEffectSourceView {
    /// The effect, as `PlayerView.effects` lists it.
    pub effect: PlayerEffect,
    /// The object's name as the viewer reads it, or "A face-down card" and "A hidden card" for one the viewer may not
    /// identify.
    pub source: String,
    /// The object, while the viewer sees it on the table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub id: Option<ObjectId>,
    /// How long it lasts ("until end of turn"); left out for one that lasts as long as its source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub duration: Option<String>,
    /// Whom a "you" or "your" in the duration means: the controller of the effect; left out where it says neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub by: Option<PlayerId>,
}

/// One thing that changes an object now with its source, for the preview: an effect or static ability, an attachment,
/// an emblem, counters or a copy effect. Identical ones from sources of one name are one line with their count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModifierView {
    /// What it does in words, all sources together: "+2/+2", "+1/+1, Flying", "Can't block", "Copy of Grizzly Bears".
    pub effect: String,
    /// Where it comes from: a card's name, "+1/+1 counter", "The Ring", or "A face-down card" and "A hidden card" for a
    /// source the viewer may not identify.
    pub source: String,
    /// The players `effect` ends with, for the client to name: "Can't attack", "Goaded by"; left out while none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PlayerId>>", optional)]
    pub players: Vec<PlayerId>,
    /// The objects it comes from that the viewer sees on the table, for the client to point at; left out while none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ObjectId>>", optional)]
    pub sources: Vec<ObjectId>,
    /// How many identical sources add up to it.
    pub count: u32,
    /// How long it lasts ("until end of turn"); left out for one that lasts as long as its source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub duration: Option<String>,
    /// Whom a "you" or "your" in the duration means: the controller of the effect; left out where it says neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub by: Option<PlayerId>,
}

/// Whether a number is 0, so serialization can leave it out (serde hands over a reference).
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(value: &i32) -> bool {
    *value == 0
}

/// Whether a count of cards is 0, so serialization can leave it out.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_no_card(value: &u32) -> bool {
    *value == 0
}

/// An activated ability of an object in the words of its card, for a menu to name what `PriorityOptions` offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ActivatedView {
    /// Its address, as `PriorityOptions.abilities` lists it; left out for a plain tap-for-mana ability, which the payment
    /// offers as a `ManaOption` with the index of the ability among `ObjectView.abilities`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ability: Option<AbilityRef>,
    /// The cost in oracle wording (`{2}, {T}, Sacrifice Mind Stone`, `+1` for a loyalty ability); empty when it has no words.
    pub cost: String,
    /// What it does in oracle wording; see `unworded` for an ability the writer cannot word.
    pub effect: String,
    /// What each target specification targets, in the words of the effect; left out while it targets nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub targets: Vec<String>,
    /// The loyalty cost of a planeswalker's loyalty ability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub loyalty: Option<LoyaltyCost>,
    /// Whether it is a mana ability (CR 605), which needs no priority and uses no stack.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub mana: bool,
    /// Whether it is a mana ability activated at priority like any other ability (one that also rolls a die, discards or
    /// untaps, or whose cost asks which permanents to tap or sacrifice): `PriorityOptions.abilities` offers it.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub announced: bool,
    /// The keyword line that adds it (`Cycling {2}`, `Equip {1}`), when a keyword does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub keyword: Option<String>,
    /// Whether neither the card writer nor the printed card has words for it: `effect` then is its keyword line, or
    /// "Use its ability.".
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub unworded: bool,
    /// What a mana ability adds, one way for each way its controller can use it now (the number counted now, the
    /// chosen colour); left out for any other ability and while it cannot be used now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ManaWayView>>", optional)]
    pub ways: Vec<ManaWayView>,
}

/// One way to use a mana ability: the mana it adds and what the use takes besides the tap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ManaWayView {
    /// The mana one use adds, in order (Sol Ring: two colorless).
    pub mana: Vec<ManaType>,
    /// Mana the use costs (a Signet's `{1}`); left out for none.
    #[serde(default, skip_serializing_if = "no_symbols")]
    #[ts(as = "Option<ManaCost>", optional)]
    pub cost: ManaCost,
    /// Whether the use sacrifices its source (a Treasure); left out while false.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub sacrifice: bool,
    /// Whether the use leaves its source untapped (a Devotee); left out while false.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub tapless: bool,
    /// The permanents and emblems of others that change what the use adds, whose mana `mana` holds already; left out
    /// while it is all the source's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ManaSourceView>>", optional)]
    pub by: Vec<ManaSourceView>,
}

/// What one permanent or emblem adds to the mana of another (Wild Growth, Mirari's Wake, a Delves modifier).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ManaSourceView {
    /// Its name as the viewer may know it.
    pub name: String,
    /// The object, when the viewer sees it; left out else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub id: Option<ObjectId>,
    /// How much more mana it makes of the use; less than 0 for a rule that takes some away.
    pub more: i32,
    /// The mana it adds; left out for a rule that multiplies or replaces the source's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ManaType>>", optional)]
    pub mana: Vec<ManaType>,
}

/// The mana a player can make now with their pool and their untapped permanents, by the reckoning of the payments:
/// public, the same for every viewer, and without what only a hand would add.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ManaNowView {
    /// The most mana one payment could spend on anything.
    pub total: u32,
    /// The most of each kind, in the order of `ManaPool.counts`; a source of two kinds counts for both.
    pub kinds: [u32; 6],
    /// What the total is made of; a part with `only` is not in the total.
    pub parts: Vec<ManaPartView>,
}

/// A part of the mana a player can make now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ManaPartView {
    /// What makes it.
    pub from: ManaFromView,
    /// The name of a `Named` or `Bonus` part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// One object of that name, when the viewer sees it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub id: Option<ObjectId>,
    /// How many sources it stands for; left out for the pool and a bonus.
    #[serde(default, skip_serializing_if = "is_no_card")]
    #[ts(as = "Option<u32>", optional)]
    pub count: u32,
    /// How much mana it is; less than 0 for a rule that takes mana away.
    pub mana: i32,
    /// What it may be spent on; left out for anything.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<SpendOn>>", optional)]
    pub only: Vec<SpendOn>,
}

/// What makes a part of a player's mana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum ManaFromView {
    /// Mana floating in the pool.
    Pool,
    /// Lands that make one mana each.
    Lands,
    /// Creatures that make one mana each.
    Creatures,
    /// Permanents of one name.
    Named,
    /// What one permanent or emblem adds to the mana of others.
    Bonus,
}

/// Whether a cost has no symbols, so serialization can leave it out.
fn no_symbols(cost: &ManaCost) -> bool {
    cost.symbols().is_empty()
}

/// What an ability on the stack belongs to when no object of the game does: the ability is named after it, not after its
/// source, which only has the ability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Granter {
    /// The Ring of the ability's controller (CR 701.54): its level `level` gave the ability to the Ring-bearer, which is
    /// the ability's source.
    Ring {
        /// The Ring level that gives the ability (2 to 4).
        level: u8,
    },
}

impl Granter {
    /// The name the stack and the log call the ability after.
    pub const fn name(self) -> &'static str {
        match self {
            Granter::Ring { .. } => "The Ring",
        }
    }

    /// What stands for the ability's source in the words of its rules ("Whenever your Ring-bearer attacks").
    pub const fn source_words(self) -> &'static str {
        match self {
            Granter::Ring { .. } => "your Ring-bearer",
        }
    }

    /// The ability's rules in the words of the rules text that gives it (CR 701.54c for the Ring), which the card writer
    /// does not word for every level; none for a level that gives no ability.
    pub const fn rules(self) -> Option<&'static str> {
        match self {
            Granter::Ring { level: 2 } => {
                Some("Whenever your Ring-bearer attacks, draw a card, then discard a card.")
            }
            Granter::Ring { level: 3 } => Some(
                "Whenever your Ring-bearer becomes blocked by a creature, that creature's controller sacrifices it at end of combat.",
            ),
            Granter::Ring { level: 4 } => Some(
                "Whenever your Ring-bearer deals combat damage to a player, each opponent loses 3 life.",
            ),
            Granter::Ring { .. } => None,
        }
    }
}

/// A card the viewer may identify, with its current (layer-derived) characteristics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
// Each flag is one independent wire field, left out of the JSON while false.
#[allow(clippy::struct_excessive_bools)]
pub struct ObjectView {
    /// The object's id.
    pub id: ObjectId,
    /// The player who owns the card.
    pub owner: PlayerId,
    /// The player who controls it.
    pub controller: PlayerId,
    /// The zone it is in.
    pub zone: Zone,
    /// Printed name.
    pub name: String,
    /// Printed mana cost, if it has one.
    pub mana_cost: Option<ManaCost>,
    /// The mana cost its owner pays now where a rule draws the colors of their costs anew (`cost_colors`): for a card
    /// off the battlefield and the stack whose cost the rule changes; left out otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cost_now: Option<ManaCost>,
    /// What each half of a split card costs its owner now, in card order: a half is cast and never the card as a whole,
    /// whose `mana_cost` is both together (CR 709.4b); left out for a half in use and for any other card.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ManaCost>>", optional)]
    pub halves: Vec<ManaCost>,
    /// Printed supertypes.
    pub supertypes: Vec<Supertype>,
    /// Current card types.
    pub types: Vec<CardType>,
    /// Printed subtypes.
    pub subtypes: Vec<Subtype>,
    /// Current colors.
    pub colors: Vec<Color>,
    /// Current power, if it has one.
    pub power: Option<i32>,
    /// Current toughness, if it has one.
    pub toughness: Option<i32>,
    /// The numbers lit up on an Attraction card (CR 717.1), ascending; left out for any other object.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<u8>>", optional)]
    pub lights: Vec<u8>,
    /// The stickers on a permanent (CR 123), in the order they were put on, each in its words; left out while it has
    /// none. The name already holds the words of its name stickers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub stickers: Vec<String>,
    /// The power a token was created with, so a client can tell it from a buffed or debuffed one; left out for any other object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<i32>", optional)]
    pub printed_power: Option<i32>,
    /// The toughness a token was created with; left out for any other object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<i32>", optional)]
    pub printed_toughness: Option<i32>,
    /// Current abilities.
    pub abilities: Vec<AbilityDef>,
    /// Names of the keywords it has now, such as `Flying` and `First strike`, in the order of its rules; left out while it has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub keywords: Vec<String>,
    /// Permanent state when on the battlefield.
    pub permanent: Option<PermanentView>,
    /// What the object is; a card when absent. An ability on the stack is named after its source and has no
    /// types, colours or abilities of its own.
    #[serde(default, skip_serializing_if = "ObjectKind::is_card")]
    #[ts(as = "Option<ObjectKind>", optional)]
    pub kind: ObjectKind,
    /// The object an ability on the stack comes from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<ObjectId>,
    /// What the ability on the stack belongs to when no object does (the Ring); `name` then names it, `source` is the
    /// permanent that has it. Left out for any other object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub granter: Option<Granter>,
    /// The rules text of an ability on the stack in the card writer's words or else its first written wording
    /// (`rules_words`), with the source's name for `~` (the granter's words when it has one); left out for any other
    /// object, for an ability neither words and while the source is hidden from the viewer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rules_text: Option<String>,
    /// What a triggered ability on the stack triggered on; left out for any other object and for a trigger whose event
    /// was about nothing the viewer may identify.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub trigger: Option<TriggerView>,
    /// What a spell or ability on the stack targets, one list for each target specification.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Vec<Target>>>", optional)]
    pub targets: Vec<Vec<Target>>,
    /// Whether each target is still legal, in the shape of `targets`: the check the spell or ability makes as it
    /// resolves (CR 608.2b), so an item whose targets are all illegal will do nothing. Left out with `targets`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Vec<bool>>>", optional)]
    pub targets_legal: Vec<Vec<bool>>,
    /// What the top item of the stack would change if it resolved now (`stack_forecast`): public and the same for every
    /// seat. Left out for any other object, and when the result hangs on a choice, a hidden card or chance.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ForecastChange>>", optional)]
    pub forecast: Vec<ForecastChange>,
    /// The variable amounts a spell or ability on the stack would work out if it resolved now (`resolve::amounts_ahead`),
    /// each with what it counts: a live preview, public and the same for every seat. Left out for any other object.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<mtg_engine::events::Counted>>", optional)]
    pub amounts: Vec<mtg_engine::events::Counted>,
    /// The counters on a permanent, by kind and number in a fixed order; left out while there are none. A planeswalker's
    /// loyalty is its loyalty counters, public like the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<(CounterKind, u32)>>", optional)]
    pub counters: Vec<(CounterKind, u32)>,
    /// The loyalty abilities of a planeswalker on the battlefield with their costs, in the order of its abilities; left
    /// out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<LoyaltyAbilityView>>", optional)]
    pub loyalty_abilities: Vec<LoyaltyAbilityView>,
    /// The permanent this one is attached to, when it is an Aura or Equipment on the battlefield.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attached_to: Option<ObjectId>,
    /// The player this one is attached to, when it is an Aura on the battlefield that enchants a player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attached_player: Option<PlayerId>,
    /// The player who protects this one, when it is a battle on the battlefield with a protector; public, like its defense.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub protector: Option<PlayerId>,
    /// The creature this one is paired with (soulbond), when both are on the battlefield; public, like an attachment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub paired_with: Option<ObjectId>,
    /// The permanents attached to this one, in id order; left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ObjectId>>", optional)]
    pub attachments: Vec<ObjectId>,
    /// What this attachment gives the permanent or player it is attached to as the layers apply it now; left out while it
    /// gives nothing or is attached to neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gives: Option<GivesView>,
    /// Everything that changes the object now, each with its source as the viewer may know it, identical ones added
    /// together; left out while nothing does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ModifierView>>", optional)]
    pub modifiers: Vec<ModifierView>,
    /// Whether the object lies face down (a foretold card in exile). The seat that may look at it sees its characteristics
    /// besides; every other seat sees an object with no name, types, colours, abilities or counters.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub face_down: bool,
    /// The face of a card with several faces the object is in use as: the half cast, the Adventure, the back face of a
    /// modal double-faced card on the stack or the battlefield. Left out for the card as a whole, which is its front face
    /// or both halves of a split card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub face: Option<u8>,
    /// Set while the permanent is a copy of another object, or the object is a copy of a spell or ability on the stack; the
    /// values above are those of the copy effect or of the original.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub copy: Option<CopyView>,
    /// The cards of a merged permanent from the top down: the values above are those of the first card and the abilities
    /// those of all; left out for any other object.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<MergedCardView>>", optional)]
    pub merged: Vec<MergedCardView>,
    /// The clauses of its rules text the engine does not run, as the card prints them, for every seat to follow; left out
    /// while there are none. The card's controller does them by hand.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ManualClause>>", optional)]
    pub manual: Vec<ManualClause>,
    /// Whether some clause of its card left to the table is owed when it resolves, which holds the controller at the
    /// by-hand window (`CardDefinition::manual_owed`; false when every clause is an activated or loyalty ability); shown
    /// wherever `manual` is and on an ability on the stack that names its source, left out while false.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub manual_owed: bool,
    /// Whether its card runs on a player's read (`CardDefinition.read` of the face in use, `docs/cards-dsl.md`, Read
    /// tier), for every seat that sees its face; left out while false.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub read: bool,
    /// Whether its card runs on a draft no player has read yet (`CardDefinition.unverified`, `docs/cards-dsl.md`, Read
    /// tier): it runs like `read` but is shown as Unverified; left out while false.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub unverified: bool,
    /// Whether the engine runs part of its card and leaves the clauses in `manual` to the table (`Partial`), as against a
    /// card played wholly by hand; shown wherever `manual` is, left out while false.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub partial: bool,
    /// The note a seat put on the object by hand, which every seat that sees the object reads; left out while there is
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
    /// What a seat gave the object by hand (`ManualAction::GrantAbility`) that still holds, a keyword in words or a
    /// line of text, which every seat that sees the object reads; left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub granted: Vec<String>,
    /// Which printed card the object shows, for a client to find its image and rules text: the card of the face in use or
    /// of the copy effect. Left out for a token, an ability, a card the game has no record of, and a face-down object to a
    /// seat that may not look at it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub identity: Option<CardIdentity>,
    /// Its activated abilities in oracle wording, in the order of its abilities; left out while it has none, and for a
    /// card in another seat's hand or library.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ActivatedView>>", optional)]
    pub activated: Vec<ActivatedView>,
    /// What the controller of a permanent chose for it (a color, a creature type, a name, a player); public, but only
    /// the controller's while the choice is secret (`chosen_secretly`); left out while it chose nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chosen: Option<Chosen>,
    /// Whether the choice is secret and not yet revealed: every seat sees that there is one, only the controller reads
    /// it; left out while false.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub chosen_secretly: bool,
    /// The permanent its controller chose for it as it entered, while that is still the permanent chosen; public, left
    /// out while there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chosen_object: Option<ObjectId>,
    /// The cards in exile linked to a permanent: those that return when it leaves or that its abilities read, encoded
    /// on it or haunting it; public like the exile, left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ObjectId>>", optional)]
    pub exiled_with: Vec<ObjectId>,
    /// The permanent whose leaving brings a card in exile back ("until ~ leaves the battlefield"); public like the exile,
    /// left out for a card that stays there and for any object that is not in exile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub exiled_until: Option<ObjectId>,
    /// What a token or an emblem says besides its keywords and `activated`, a line for each ability in the card writer's
    /// words; left out for a printed card, whose text a client finds by `identity`, and while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub token_rules: Vec<String>,
    /// Who may play a card in exile, what lets them and until when; left out for a card nobody may play and for any
    /// object that is not in exile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PlayableView>>", optional)]
    pub playable: Vec<PlayableView>,
}

/// One permission to play a card from exile (public).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlayableView {
    /// Who may play it.
    pub player: PlayerId,
    /// What lets them: a card's name as the viewer reads it, or "Foretold", "Plotted" and "Adventure".
    pub source: String,
    /// That card, while the viewer sees it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub id: Option<ObjectId>,
    /// How long it lasts ("until end of turn"); left out for a permission that lasts as long as its source or the exile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub duration: Option<String>,
    /// Whom a "you" or "your" in the duration means: the controller of the effect; left out where it says neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub by: Option<PlayerId>,
    /// Whether they cast it without paying its mana cost; left out while false.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub free: bool,
}

/// Something that waits or lasts without a permanent that shows it: a delayed triggered ability or a rule a resolved
/// spell or ability set for a while (public).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LastingView {
    /// The card it comes from as the viewer reads it.
    pub source: String,
    /// That card, while the viewer sees it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub id: Option<ObjectId>,
    /// Who controls it.
    pub controller: PlayerId,
    /// How long it lasts ("until end of turn"); left out for a trigger that waits until its event comes and for a rule
    /// that lasts for the rest of the game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub duration: Option<String>,
    /// Whether it is a delayed triggered ability that waits; left out for a rule that lasts.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub waits: bool,
    /// What the trigger or the rule does in the words of its card; left out for a source the viewer may not identify and
    /// where neither the card writer nor the card has words for it alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text: Option<String>,
    /// The objects the trigger names ("sacrifice it"), for their marks; left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ObjectId>>", optional)]
    pub about: Vec<ObjectId>,
    /// The players the trigger keeps, which its words name only as "that player"; left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PlayerId>>", optional)]
    pub players: Vec<PlayerId>,
}

/// The dungeon a player is in and the room of their venture marker (CR 309; public).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DungeonView {
    /// The dungeon in the player's command zone.
    pub object: ObjectId,
    /// The dungeon's name.
    pub name: String,
    /// The room's name.
    pub room: String,
    /// The printed text of the room's ability.
    pub text: String,
    /// The names of the rooms the marker may move to next; left out in the last room.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub next: Vec<String>,
}

/// Whether a flag is off, so serialization can leave it out (serde hands over a reference).
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(flag: &bool) -> bool {
    !*flag
}

/// Whether a Ring level is 0, which the view leaves out.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero_level(level: &u8) -> bool {
    *level == 0
}

/// A boss seat's public parts: its innate, modifier, relics, phases by round and Satchel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BossView {
    /// The phases' names, in the order they begin.
    pub phases: Vec<String>,
    /// How many have begun.
    pub begun: u32,
    /// Its innate at its level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub innate: Option<InnateView>,
    /// The fight's encounter modifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub modifier: Option<BossPartView>,
    /// Its phases by round, in the order they begin.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<RoundPhaseView>>", optional)]
    pub round_phases: Vec<RoundPhaseView>,
    /// The rounds still to end before its next phase by round begins: 1 while the current round is that phase's round;
    /// left out once every phase has begun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub phase_in: Option<u32>,
    /// The relics it brings, copies included.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<BossPartView>>", optional)]
    pub relics: Vec<BossPartView>,
    /// The cards in its Satchel now, each with its reusable mark and tax.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<BossSatchelView>>", optional)]
    pub satchel: Vec<BossSatchelView>,
    /// Its personality, how it weighs the heroes' threat when it eyes one: its name and whom it hunts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub personality: Option<BossPartView>,
}

/// One effect of a reworked boss: a card's name and rules text (public).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BossPartView {
    /// The card's name.
    pub name: String,
    /// Its rules text.
    pub text: String,
}

/// A reworked boss's innate at its level (public).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InnateView {
    /// The card's name with its level ("Brood III").
    pub name: String,
    /// Its rules text at that level.
    pub text: String,
    /// Its level, 1 to 5.
    pub level: u8,
}

/// A reworked boss's phase, which begins at the end step of the last turn of its round (public).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RoundPhaseView {
    /// The phase card's name.
    pub name: String,
    /// Its rules text.
    pub text: String,
    /// The round it begins at the end of.
    pub round: u32,
    /// Whether it has begun.
    pub begun: bool,
}

/// One card of a boss's Satchel (public).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BossSatchelView {
    /// The card's name.
    pub name: String,
    /// Whether it returns to the Satchel after each cast; otherwise it is cast once.
    pub reusable: bool,
    /// The generic mana a cast from the Satchel costs more now.
    pub tax: u32,
    /// The card in the command zone; left out before the game is made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub object: Option<ObjectId>,
}

/// A sticker sheet a seat plays with (public).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StickerSheetView {
    /// The sheet's name.
    pub name: String,
    /// Its stickers, in the order the sheet lists them.
    pub stickers: Vec<StickerView>,
}

/// One sticker of a sheet (public).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StickerView {
    /// The sticker in words: the name words, the ability or the power and toughness.
    pub text: String,
    /// The tickets it costs to put on.
    pub tickets: u32,
    /// Whether it has been put on a permanent.
    pub used: bool,
}

/// A commander a seat owns and what casting it from the command zone costs more now (public).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommanderView {
    /// The commander card.
    pub object: ObjectId,
    /// Times it was cast from the command zone this game.
    pub casts: u32,
    /// The generic mana it costs more to cast from the command zone (the tax).
    pub tax: u32,
}

/// The combat damage one commander has dealt to a seat this game (public).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommanderDamageView {
    /// The commander that dealt it.
    pub commander: ObjectId,
    /// The commander's name: commanders are public wherever they are, so every seat names it while it is in a hand or
    /// a library.
    pub name: String,
    /// The damage, summed over the game.
    pub damage: u32,
}

/// The companion a seat named and where it is (CR 702.139). Every seat sees that it exists; which card it is, only its
/// owner sees until it is revealed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CompanionView {
    /// Whether it is still hidden, revealed outside the game or brought into it.
    pub stage: CompanionStage,
    /// The card's name: the owner's from the start, every seat's once it is revealed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// The object the card became once it is brought into the game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub object: Option<ObjectId>,
}

/// One seat as a viewer sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[allow(clippy::struct_excessive_bools)] // independent public facts of a seat
pub struct PlayerView {
    /// The seat.
    pub seat: PlayerId,
    /// Life total.
    pub life: i32,
    /// Why the player lost, once they have.
    pub lost: Option<LossReason>,
    /// By whom and by what they fell; left out while they play and where the reason says it all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fall: Option<Fall>,
    /// The number of the turn in which they lost; left out while they play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub lost_turn: Option<u32>,
    /// Mana floating in the pool.
    pub mana: ManaPool,
    /// The mana they can make now and where it comes from; left out while they can make none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mana_now: Option<ManaNowView>,
    /// The counters on the player (poison, energy, experience and the like), by kind in a fixed order; public, and left
    /// out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<(CounterKind, u32)>>", optional)]
    pub counters: Vec<(CounterKind, u32)>,
    /// Whether the player has the city's blessing (CR 702.131), which they keep for the rest of the game; public, and left
    /// out while they do not.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub citys_blessing: bool,
    /// Whether the player has an enduring story (storied), which they keep for the rest of the game; public, and left out
    /// while they do not.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub enduring_story: bool,
    /// The player's speed (CR 702.179), 1 to 4 with 4 max speed; public, and left out while they have none.
    #[serde(default, skip_serializing_if = "is_zero_level")]
    #[ts(as = "Option<u8>", optional)]
    pub speed: u8,
    /// The level of the player.s Ring (CR 701.54); public, and left out while the Ring has not tempted them.
    #[serde(default, skip_serializing_if = "is_zero_level")]
    #[ts(as = "Option<u8>", optional)]
    pub ring_level: u8,
    /// The creature that is the player.s Ring-bearer; public, and left out while they have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<ObjectId>", optional)]
    pub ring_bearer: Option<ObjectId>,
    /// The dungeon the player is in; public, and left out while they are in none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub dungeon: Option<DungeonView>,
    /// How many dungeons the player has completed; public, and left out while none.
    #[serde(default, skip_serializing_if = "is_no_card")]
    #[ts(as = "Option<u32>", optional)]
    pub dungeons_completed: u32,
    /// The Auras that enchant the player, in id order; public, and left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ObjectId>>", optional)]
    pub enchanted_by: Vec<ObjectId>,
    /// The rules in force on the player and the keywords the player has; public, and left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PlayerEffect>>", optional)]
    pub effects: Vec<PlayerEffect>,
    /// The effects of `effects` an object brings, each with that object: one entry per object and effect; public, and
    /// left out while none does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PlayerEffectSourceView>>", optional)]
    pub sources: Vec<PlayerEffectSourceView>,
    /// Whether the player is a Spirit: at 0 life, kept in the game by a living teammate (campaign fights); left out
    /// while false.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub spirit: bool,
    /// The hero a seat of a boss's side eyes next under the spotlight (campaign fights); left out for other seats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub eyes: Option<PlayerId>,
    /// A boss seat's phases: their names in order and how many have begun; left out for a seat with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub boss: Option<BossView>,
    /// Mulligans taken.
    pub mulligans: u32,
    /// Opening-hand progress.
    pub mulligan: MulliganStatus,
    /// Hand; cards listed only for its owner, or for every seat when the table has open hands.
    pub hand: ZoneView,
    /// Library; the count only, never the cards but the top one while a rule or the table has it revealed to every seat.
    pub library: ZoneView,
    /// The top card of the library while a rule or the table has it revealed; left out otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub revealed_top: Option<ObjectId>,
    /// The top cards of the library the viewer may identify, top first: of their own library those they looked at, of
    /// another's the top card while a rule lets them look at it any time. Left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ObjectId>>", optional)]
    pub known_top: Vec<ObjectId>,
    /// The cards of the hand that the seat showed to every seat by hand and that are still there, or the whole hand while
    /// a rule has it played revealed; left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ObjectId>>", optional)]
    pub revealed_hand: Vec<ObjectId>,
    /// Graveyard (public).
    pub graveyard: ZoneView,
    /// How full the graveyard is for the cards that ask for it (threshold, delirium): asked by the seat's face-up
    /// permanents and the cards in its graveyard, and for its owner by those in their hand and command zone. Left out
    /// while no card asks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PileGoalView>>", optional)]
    pub graveyard_goals: Vec<PileGoalView>,
    /// Command zone (public): the commanders, the junkyard (the Attractions put there, CR 717.6a) and the rest; the
    /// face-down cards of the Attraction deck and the Satchel are not in it.
    pub command: ZoneView,
    /// The cards of a Delves hero's Satchel (public), in the order they were set up: earned cards its owner may cast like
    /// cards in hand; left out while it is empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ObjectId>>", optional)]
    pub satchel: Vec<ObjectId>,
    /// The cards left in the seat's Attraction deck (CR 717.2), face down in its command zone; left out while there are
    /// none.
    #[serde(default, skip_serializing_if = "is_no_card")]
    #[ts(as = "Option<u32>", optional)]
    pub attraction_deck: u32,
    /// The cards left in the seat's Contraption deck, face down in its command zone; left out while there are none.
    #[serde(default, skip_serializing_if = "is_no_card")]
    #[ts(as = "Option<u32>", optional)]
    pub contraption_deck: u32,
    /// The sprocket, 1 to 3, the seat's sprocket marker is on; left out before it first moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sprocket_marker: Option<u8>,
    /// The sticker sheets the seat plays with (CR 123), public; left out while it has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<StickerSheetView>>", optional)]
    pub sticker_sheets: Vec<StickerSheetView>,
    /// The commanders the seat owns, wherever they are, with the times each was cast from the command zone and the tax
    /// it carries; public, and left out outside Commander.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<CommanderView>>", optional)]
    pub commanders: Vec<CommanderView>,
    /// The combat damage commanders have dealt to the seat, one entry for each commander that dealt any; public, and
    /// left out while there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<CommanderDamageView>>", optional)]
    pub commander_damage: Vec<CommanderDamageView>,
    /// The combat damage from one commander that makes a player lose at this table: the table's amount or the
    /// format's 21; left out when nothing makes a player lose to it (Normal, or a table that turned the rule off). The
    /// same for every seat, so a client never derives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub commander_lethal: Option<u32>,
    /// The companion the seat named; left out when it named none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub companion: Option<CompanionView>,
    /// Clock extensions the seat holds (public). The engine does not know them: the server fills them in, and a view
    /// made from the engine state alone says 0.
    pub bank: u8,
    /// Wall milliseconds the seat has used on turns of its own this game, the running turn up to the send included
    /// (public). A turn runs from its start to the next turn's start; time while no seat is connected does not count.
    /// The server fills it in and a view made from the engine state alone says 0.
    pub turn_time_ms: u64,
    /// Whether `turn_time_ms` keeps growing from the send on (the seat's turn runs and is counted); left out otherwise.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub turn_time_running: bool,
    /// Whether a client is connected to the seat right now (public, like the lobby's `connected`). The engine does not
    /// know it: the server fills it in, and a view made from the engine state alone says true. Never stored or hashed.
    pub connected: bool,
}

/// Where the turn is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TurnView {
    /// Turn number, from 1.
    pub number: u32,
    /// The round of the turn, from 1 (0 before the first turn): every seat in play has had a turn, from the first player's
    /// seat on (every team once when teams share their turns); an extra turn does not advance it.
    pub round: u32,
    /// The active player; once they have left the game, the seat the turn belongs to (see `active_left`).
    pub active: PlayerId,
    /// Whether the turn goes on without an active player, whose seat `active` names (CR 800.4); left out otherwise,
    /// and in a game that has ended or has not begun its turns. The same for every seat, so a client never derives it.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub active_left: bool,
    /// Whether the turn is an extra turn (CR 500.7); left out otherwise.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub extra: bool,
    /// The players who still have an extra turn to take, the one taken first last; left out when there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PlayerId>>", optional)]
    pub extra_turns: Vec<PlayerId>,
    /// The current step.
    pub step: Step,
    /// Lands the active player has played this turn.
    pub lands_played: u32,
    /// Whether it is day or night (CR 726); left out while it is neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub day_night: Option<DayNight>,
    /// The monarch (CR 724); left out while nobody is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub monarch: Option<PlayerId>,
    /// The player who has the initiative (CR 725); left out while nobody has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub initiative: Option<PlayerId>,
    /// The player who controls the active player this turn (CR 722); left out while the active player controls themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub controlled_by: Option<PlayerId>,
}

/// Who holds priority and who has passed in this round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PriorityView {
    /// The player who holds priority.
    pub holder: PlayerId,
    /// Players who have passed since the last action.
    pub passed: Vec<PlayerId>,
    /// The holder's teammates who hold their team's priority with them and have not passed, in turn order, where teams
    /// share their turns (CR 805.5: any of them may act, and the team passes once all have); absent when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PlayerId>>", optional)]
    pub team: Vec<PlayerId>,
}

/// An attacking creature and what blocks it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AttackerView {
    /// The attacker.
    pub object: ObjectId,
    /// What it attacks.
    pub target: AttackTarget,
    /// Whether it has been blocked.
    pub blocked: bool,
    /// Creatures blocking it.
    pub blockers: Vec<ObjectId>,
}

/// Combat in progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CombatView {
    /// Declared attackers.
    pub attackers: Vec<AttackerView>,
    /// Whether attackers have been declared this combat.
    pub attackers_declared: bool,
    /// Defending players who have declared blockers.
    pub blockers_declared: Vec<PlayerId>,
}

/// The table as a viewer sees it: everything but the objects themselves.
///
/// Every event batch carries a fresh one, so a client never derives any of it from events.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TableView {
    /// The seat this view was built for. A spectator's names the seat they sit beside, or the number of seats, which is no
    /// seat, for one on the table's side (see `spectator`).
    pub viewer: PlayerId,
    /// Whether the viewer is a spectator, no seat of the table: every public zone is listed and no hand unless the table
    /// has open hands. Told in every table of that viewer, so a client never counts seats; left out for a seat.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub spectator: bool,
    /// The players who keep their hand from spectators, in seat order: told to spectators alone, so no seat learns who
    /// does. Left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<PlayerId>>")]
    pub hiding: Vec<PlayerId>,
    /// Name of the format being played.
    pub format: String,
    /// What the table's creator set in place of the format's values; left out when nothing is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub house_rules: Option<HouseRules>,
    /// Coarse game stage.
    pub stage: Stage,
    /// The player who took the first turn.
    pub first_player: PlayerId,
    /// Turn position.
    pub turn: TurnView,
    /// Priority round, if one is under way.
    pub priority: Option<PriorityView>,
    /// All seats in seat order.
    pub players: Vec<PlayerView>,
    /// The shared battlefield: the permanents that are phased in.
    pub battlefield: ZoneView,
    /// The permanents that are phased out (CR 702.26): still on the battlefield, treated as though they don't exist, and
    /// public to every seat; left out while there are none. Their objects have the zone `PhasedOut`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ObjectId>>", optional)]
    pub phased_out: Vec<ObjectId>,
    /// The stack, top last.
    pub stack: ZoneView,
    /// The shared exile zone.
    pub exile: ZoneView,
    /// What waits or lasts without a permanent that shows it, the delayed triggers first; public, and left out while
    /// there is nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<LastingView>>", optional)]
    pub lasting: Vec<LastingView>,
    /// Combat in progress.
    pub combat: CombatView,
    /// What combat damage would do, while it is still ahead; derived from public state, so every seat sees the same.
    pub combat_forecast: Option<CombatForecast>,
    /// The result once the game is over.
    pub result: Option<GameResult>,
    /// The cards of the loop of mandatory actions that drew the game (CR 104.4b); left out otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub loop_draw: Option<Vec<String>>,
    /// The tokens the viewer's own cards make, in any zone, by card name: the manual panel offers them. Left out for a
    /// spectator and while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<TokenOfferView>>", optional)]
    pub tokens: Vec<TokenOfferView>,
}

/// Everything one viewer may know about the game right now: the table plus every object they may identify.
///
/// On the wire the table fields and `objects` form one flat JSON object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StateView {
    /// Everything but the objects.
    #[serde(flatten)]
    pub table: TableView,
    /// Every object the viewer may identify, in id order.
    // One that equals an earlier one in all but its id crosses the wire short, as in `EventBatch::objects`.
    #[serde(with = "crate::alike")]
    #[ts(as = "Vec<ObjectView>")]
    pub objects: Vec<ObjectView>,
}

/// A token one of the viewer's cards makes, which the viewer can make by hand with every ability
/// (`ManualToken::Card`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TokenOfferView {
    /// The name of the card that makes it; with `index`, what `ManualToken::Card` names.
    pub card: String,
    /// Its place among the tokens that card makes.
    pub index: u32,
    /// The token's name.
    pub name: String,
    /// Its colors; none is colorless.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<Color>,
    /// Its card types.
    pub types: Vec<CardType>,
    /// Its subtypes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtypes: Vec<Subtype>,
    /// Its power, for a creature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<i32>,
    /// Its toughness, for a creature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toughness: Option<i32>,
    /// The words of each of its abilities.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
}
