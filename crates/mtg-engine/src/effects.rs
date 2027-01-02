//! Continuous effects: what they change, which objects they touch and how long they last.

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
pub use mtg_cards::modify::Duration;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, CardTypes, Subtype, Supertype};
use mtg_core::color::ColorSet;
use mtg_core::ids::{EffectId, ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use crate::characteristics::Characteristics;
use crate::land_types::is_land_type;
use crate::object::{GameObject, ObjectRef, PermanentState};
use crate::state::GameState;
use crate::turn::Step;
use crate::zones::Zone;

/// A layer of the continuous-effect system (CR 613.1); effects apply in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Layer {
    /// Layer 1: copy effects.
    Copy,
    /// Layer 2: control-changing effects.
    Control,
    /// Layer 3: text-changing effects.
    Text,
    /// Layer 4: type-changing effects.
    Type,
    /// Layer 5: color-changing effects.
    Color,
    /// Layer 6: ability adding and removing effects.
    Ability,
    /// Layer 7a: characteristic-defining power and toughness.
    PtCharacteristicDefining,
    /// Layer 7b: effects that set power and toughness.
    PtSet,
    /// Layer 7c: effects that modify power and toughness (and counters).
    PtModify,
    /// Layer 7d: effects that switch power and toughness.
    PtSwitch,
}

/// Which objects an effect applies to.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Selector {
    /// Exactly these objects, named when the effect began (CR 611.2c). One that has changed zones since is a new
    /// object (CR 400.7) and is not among them.
    Objects(Vec<ObjectRef>),
    /// Every creature, judged by the characteristics built up to the effect's layer.
    AllCreatures,
    /// Every creature a player controls.
    CreaturesControlledBy(PlayerId),
    /// The objects on the battlefield that match whenever the restriction is read, those that arrived after it began among
    /// them: only an effect that changes no characteristic and no controller has such a group (CR 611.2c).
    Arriving(Box<crate::later_arrivals::LaterArrivals>),
}

impl Selector {
    /// Whether this selector and `other` name different objects only, so that an effect on one cannot meet an effect on
    /// the other.
    pub(crate) fn apart_from(&self, other: &Selector) -> bool {
        match (self, other) {
            (Selector::Objects(mine), Selector::Objects(theirs)) => mine
                .iter()
                .all(|one| theirs.iter().all(|two| one.id != two.id)),
            _ => false,
        }
    }

    /// The objects with these ids as they are now; an id no object answers to is left out.
    pub fn objects(state: &GameState, ids: impl IntoIterator<Item = ObjectId>) -> Selector {
        Selector::Objects(
            ids.into_iter()
                .filter_map(|id| state.object(id).map(GameObject::reference))
                .collect(),
        )
    }

    /// Whether the effect touches `object` given its characteristics and its controller so far.
    pub(crate) fn matches(
        &self,
        object: &GameObject,
        so_far: &Characteristics,
        controller: PlayerId,
    ) -> bool {
        match self {
            Selector::Objects(named) => named.contains(&object.reference()),
            Selector::AllCreatures => so_far.types.contains(CardType::Creature),
            Selector::CreaturesControlledBy(player) => {
                so_far.types.contains(CardType::Creature) && controller == *player
            }
            // The layers judge such a group on the characteristics they have built (`layers::footprint`).
            Selector::Arriving(_) => false,
        }
    }
}

/// The text box an object takes from another (`Modification::R612TextBoxOf`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct R612TextBox {
    /// The object whose text box it is.
    pub donor: ObjectId,
    /// The abilities its rules text holds, each with its index among the rules of the donor's card; a keyword among them
    /// is given as a keyword.
    pub given: Vec<Borrowed>,
    /// Its plain mana abilities.
    pub mana: Vec<mtg_cards::definition::AbilityDef>,
}

/// An activated ability of another object, which an object has (`Modification::GainAbilities`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Borrowed {
    /// The card the ability is printed on.
    pub donor: ObjectId,
    /// The ability's index among the rules of that card.
    pub index: usize,
    /// The ability.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub body: Arc<Ability>,
    /// Whether the ability is one the donor has but its card does not print: `index` is then its place among the activated
    /// abilities the donor has (`Grant::R111Lent`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub r111_current: bool,
}

/// The ability of an ability sticker on another object, which an object has (`Modification::R114StickerAbilities`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct R114StickerGiven {
    /// The sticker.
    pub at: crate::un34_stickers::StickerAt,
    /// Its ability.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub body: Arc<Ability>,
}

/// What an effect changes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Modification {
    /// Adds a card type (layer 4).
    AddType(CardType),
    /// Removes a card type (layer 4).
    RemoveType(CardType),
    /// Makes these the card types (layer 4); the creature types go when it is no longer a creature.
    SetTypes(CardTypes),
    /// Adds a supertype (layer 4): "enchanted permanent is legendary".
    AddSupertype(Supertype),
    /// Removes a supertype (layer 4): "~ isn't legendary if it's a token".
    RemoveSupertype(Supertype),
    /// Adds a subtype (layer 4).
    AddSubtype(Subtype),
    /// Removes a subtype (CR 205.1b).
    R2051RemoveSubtype(Subtype),
    /// Replaces the creature types with these (layer 4); the other subtypes stay (CR 205.1b).
    SetCreatureTypes(Vec<Subtype>),
    /// Makes these the only artifact types (layer 4); the other subtypes stay (CR 205.1a).
    Cle2SetArtifactTypes(Vec<Subtype>),
    /// Makes these the land types (layer 4): the land types and the abilities it had are gone and it has the mana ability of
    /// each basic land type among them (CR 305.7); the other subtypes stay.
    SetLandTypes(Vec<Subtype>),
    /// Makes the object every creature type (layer 4): changeling (CR 702.73).
    AddAllCreatureTypes,
    /// Replaces the colors (layer 5).
    SetColors(ColorSet),
    /// Adds words in front of the name, as a name sticker does (layer 3, a text change of the name).
    AddNameWords(String),
    /// Adds words to the name behind some of its own (layer 3), where the sticker was put.
    Ce6AddNameWords {
        /// The words.
        words: String,
        /// After how many words of the name they go.
        after: u32,
    },
    /// Replaces the name (layer 3): "named Legitimate Businessperson". Name stickers put on before it are gone with the
    /// old name.
    SetName(String),
    /// Gives it every name of a nonlegendary creature card in addition to its own (layer 3, the Spy Kit rulings).
    R2013AllCreatureNames,
    /// A line of text the table follows by hand (layer 6): it changes nothing the engine runs and `granted_text` lists it.
    GrantText(String),
    /// Adds colours to the ones it has (layer 5).
    AddColors(ColorSet),
    /// Adds a keyword ability (layer 6); `keywords_of` reads it and `characteristics` leaves it alone.
    AddKeyword(#[cfg_attr(feature = "ts", ts(type = "unknown"))] Keyword),
    /// Adds these keyword abilities, one at a time in the order listed (layer 6): the keywords other objects have, as a
    /// static ability that copies them found them.
    AddKeywords(#[cfg_attr(feature = "ts", ts(type = "unknown"))] Vec<Keyword>),
    /// Removes a keyword ability (layer 6), printed or granted before it; `keywords_of` reads it.
    RemoveKeyword(#[cfg_attr(feature = "ts", ts(type = "unknown"))] Keyword),
    /// Removes every keyword ability of the kind, whatever its parameter (layer 6): all landwalk, protection, ward or
    /// "bands with other".
    RemoveKeywordKind(
        #[cfg_attr(
            feature = "ts",
            ts(type = "\"Landwalk\" | \"Protection\" | \"Ward\" | \"BandsWithOther\"")
        )]
        mtg_cards::rmt7_kinds::KeywordKind,
    ),
    /// Removes a keyword ability and keeps the object from having or gaining it afterwards (layer 6).
    LockKeyword(#[cfg_attr(feature = "ts", ts(type = "unknown"))] Keyword),
    /// Gives an activated or a triggered ability (layer 6); `ability_reader` lists it under an address of its own.
    GrantAbility(#[cfg_attr(feature = "ts", ts(type = "unknown"))] Arc<Ability>),
    /// Gives the activated abilities printed on other cards (layer 6): the cards the static ability named when the layers
    /// were worked out, each with its ability and its place among the rules of its card; `ability_reader` lists each under an
    /// address of its own.
    GainAbilities(Vec<Borrowed>),
    /// Gives the abilities of these ability stickers, which are on other objects (layer 6, CR 123): the stickers the static
    /// ability found on the objects it names when the layers were worked out; `ability_reader` lists each under the
    /// sticker as its address.
    R114StickerAbilities(Vec<R114StickerGiven>),
    /// Takes away every ability the object has so far (layer 6): the printed ones, the plain mana abilities and
    /// those granted earlier. What is granted after it still counts.
    LoseAbilities,
    /// Takes away every ability but mana abilities (layer 6, CR 605): the plain mana abilities stay.
    LoseAbilitiesExceptMana,
    /// Takes away the one ability at this address (layer 6): "~ loses this ability". The object of the address is the one
    /// the ability was activated from; the others of its abilities stay.
    LoseAbility(crate::abilities::AbilityRef),
    /// Changes the controller (layer 2).
    SetController(PlayerId),
    /// Replaces every instance of one word of the text with another (layer 3, CR 612).
    ChangeText {
        /// The word replaced.
        from: crate::text_change::TextWord,
        /// The word written.
        to: crate::text_change::TextWord,
    },
    /// The two objects the effect changes exchange their text boxes (layer 3, CR 612.1): each takes the rules text the
    /// other's copiable values gave it as the exchange began (`R612TextBoxOf`), whatever becomes of the other; with any
    /// other number of objects it changes nothing.
    R612ExchangeTextBoxes,
    /// The object's text box is the one the donor's copiable values give (layer 3, CR 612.1): its own printed abilities,
    /// keywords and plain mana abilities give way to the donor's. Worked out from `R612ExchangeTextBoxes` by the layers.
    R612TextBoxOf(R612TextBox),
    /// Sets power and toughness (layer 7b).
    SetPowerToughness {
        /// New power.
        power: i32,
        /// New toughness.
        toughness: i32,
    },
    /// Sets the power alone (layer 7b).
    SetPower(i32),
    /// Sets the toughness alone (layer 7b).
    SetToughness(i32),
    /// Adds to power and toughness (layer 7c).
    ModifyPowerToughness {
        /// Power delta.
        power: i32,
        /// Toughness delta.
        toughness: i32,
    },
    /// Switches power and toughness (layer 7d).
    SwitchPowerToughness,
    /// The object can't attack: a restriction with no layer that `can_attack` reads.
    CantAttack,
    /// The object can't block: a restriction with no layer that `block_options` reads.
    CantBlock,
    /// Players other than its controller can't gain control of the object: a restriction with no layer that the control
    /// layer reads (`r1012_control_kept`).
    R1012ControlKept,
    /// The object can't be enchanted: a restriction with no layer that attaching an Aura and targeting with an Aura spell
    /// read (`r3034_cant_be_enchanted`).
    R3034CantBeEnchanted,
    /// The object does not untap during its controller's untap step: a restriction with no layer that `steps` reads.
    DoesntUntap,
    /// Damage dealt to the object that would remove all its loyalty counters removes all but one (a restriction with no
    /// layer that the fold of the damage reads, CR 120.3c).
    R6700KeepsLastLoyalty,
    /// The object can't be turned face up: a restriction with no layer that the special action of turning it up reads.
    CantBeTurnedFaceUp,
    /// The object can't be returned to pay a beam me up cost: a restriction with no layer that the cast with beam me up
    /// reads.
    R119CantBeBeamedUp,
    /// The object can't be blocked: a restriction with no layer that `block_options` reads.
    CantBeBlocked,
    /// The object can't be blocked by the creatures the selector names, judged when blockers are declared as `controller`
    /// and `source` see them ("you", "this"): a restriction with no layer that `block_options` reads.
    CantBeBlockedBy {
        /// The blockers it keeps out.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        by: mtg_cards::refs::Selector,
        /// Who "you" is for the selector.
        controller: PlayerId,
        /// What "this" is for the selector.
        source: ObjectRef,
    },
    /// The object can block only the attackers the selector names, judged when blockers are declared as `controller`
    /// and `source` see them: a restriction with no layer that `block_options` reads.
    CanBlockOnly {
        /// The attackers it may block.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        only: mtg_cards::refs::Selector,
        /// Who "you" is for the selector.
        controller: PlayerId,
        /// What "this" is for the selector.
        source: ObjectRef,
    },
    /// The object can't be blocked except by this many creatures together or more: a restriction with no layer that
    /// the block rules read beside menace.
    MinBlockers(u32),
    /// The object can't be blocked by more than this many creatures together: a restriction with no layer that the
    /// block rules read.
    MaxBlockers(u32),
    /// The object can't be blocked unless every creature the defending player controls blocks it: a restriction with no
    /// layer that the block rules read beside menace.
    BlockedByAll,
    /// The object can block this many creatures beyond the first each combat (a restriction, no layer): "can block an
    /// additional creature each combat" (CR 509.1a).
    BlocksAdditional(u32),
    /// The object can't attack `you`, the planeswalkers `you` controls or both: a restriction with no layer that the
    /// attack declaration reads.
    CantAttackYou {
        /// The player it protects: the controller of the effect or ability.
        you: PlayerId,
        /// Whether it protects the player, their planeswalkers or both.
        #[cfg_attr(feature = "ts", ts(type = "\"Player\" | \"Planeswalkers\" | \"Both\""))]
        attacked: mtg_cards::modify::Attacked,
    },
    /// The object can't attack these players or the planeswalkers they control: a restriction with no layer that the
    /// attack declaration reads.
    R6601CantAttackPlayers {
        /// The players it can't attack.
        players: Vec<PlayerId>,
    },
    /// The object can't attack its owner, the planeswalkers its owner controls or both: a restriction with no layer that
    /// the attack declaration reads.
    CantAttackOwner {
        /// Whether it protects the owner, their planeswalkers or both.
        #[cfg_attr(feature = "ts", ts(type = "\"Player\" | \"Planeswalkers\" | \"Both\""))]
        attacked: mtg_cards::modify::Attacked,
    },
    /// The object can't be blocked unless it is attacking its owner or a permanent its owner controls: a restriction with
    /// no layer that the block declaration reads.
    CantBeBlockedUnlessAttackingOwner,
    /// The object is goaded by `by` (CR 701.15): a restriction with no layer that the attack declaration reads; it attacks
    /// each combat if able and attacks a player other than the goader if able.
    Goaded {
        /// The goader.
        by: PlayerId,
    },
}

impl Modification {
    /// Whether this sets a characteristic to a value whatever it was ("becomes an enchantment", "has base power and
    /// toughness 2/4"), so that an identical one made later leaves the same result as the two together.
    pub const fn sets_absolutely(&self) -> bool {
        matches!(
            self,
            Modification::SetTypes(_)
                | Modification::SetCreatureTypes(_)
                | Modification::Cle2SetArtifactTypes(_)
                | Modification::SetLandTypes(_)
                | Modification::SetColors(_)
                | Modification::SetPowerToughness { .. }
                | Modification::SetPower(_)
                | Modification::SetToughness(_)
        )
    }

    /// The layer this kind of modification belongs to, or `None` for a restriction, which changes no characteristic.
    pub const fn layer(&self) -> Option<Layer> {
        Some(match self {
            Modification::SetController(_) => Layer::Control,
            Modification::ChangeText { .. }
            | Modification::R612ExchangeTextBoxes
            | Modification::R612TextBoxOf(_)
            | Modification::AddNameWords(_)
            | Modification::Ce6AddNameWords { .. }
            | Modification::R2013AllCreatureNames
            | Modification::SetName(_) => Layer::Text,
            Modification::AddType(_)
            | Modification::RemoveType(_)
            | Modification::SetTypes(_)
            | Modification::AddSupertype(_)
            | Modification::RemoveSupertype(_)
            | Modification::AddSubtype(_)
            | Modification::R2051RemoveSubtype(_)
            | Modification::SetCreatureTypes(_)
            | Modification::Cle2SetArtifactTypes(_)
            | Modification::SetLandTypes(_)
            | Modification::AddAllCreatureTypes => Layer::Type,
            Modification::SetColors(_) | Modification::AddColors(_) => Layer::Color,
            Modification::AddKeyword(_)
            | Modification::AddKeywords(_)
            | Modification::LockKeyword(_)
            | Modification::RemoveKeyword(_)
            | Modification::RemoveKeywordKind(_)
            | Modification::GrantText(_)
            | Modification::GrantAbility(_)
            | Modification::LoseAbility(_)
            | Modification::GainAbilities(_)
            | Modification::R114StickerAbilities(_)
            | Modification::LoseAbilities
            | Modification::LoseAbilitiesExceptMana => Layer::Ability,
            Modification::SetPowerToughness { .. }
            | Modification::SetPower(_)
            | Modification::SetToughness(_) => Layer::PtSet,
            Modification::ModifyPowerToughness { .. } => Layer::PtModify,
            Modification::SwitchPowerToughness => Layer::PtSwitch,
            Modification::CantAttack
            | Modification::CantAttackYou { .. }
            | Modification::R6601CantAttackPlayers { .. }
            | Modification::CantAttackOwner { .. }
            | Modification::CantBeBlockedUnlessAttackingOwner
            | Modification::CantBlock
            | Modification::R1012ControlKept
            | Modification::R3034CantBeEnchanted
            | Modification::DoesntUntap
            | Modification::R6700KeepsLastLoyalty
            | Modification::CantBeTurnedFaceUp
            | Modification::R119CantBeBeamedUp
            | Modification::CantBeBlocked
            | Modification::CantBeBlockedBy { .. }
            | Modification::CanBlockOnly { .. }
            | Modification::MinBlockers(_)
            | Modification::MaxBlockers(_)
            | Modification::BlockedByAll
            | Modification::BlocksAdditional(_)
            | Modification::Goaded { .. } => return None,
        })
    }

    pub(crate) fn apply(&self, chars: &mut Characteristics) {
        match self {
            Modification::AddNameWords(words) => {
                chars.name_words.push(words.clone());
                chars.ce6_name_after.push(0);
            }
            Modification::Ce6AddNameWords { words, after } => {
                chars.name_words.push(words.clone());
                chars.ce6_name_after.push(*after);
            }
            Modification::SetName(name) => chars.set_name(name),
            Modification::R2013AllCreatureNames => chars.r2013_names = crate::characteristics::R2013Names::AllCreatureNames,
            Modification::AddType(ty) => chars.types = chars.types.with(*ty),
            Modification::RemoveType(ty) => chars.types = without(chars.types, *ty),
            Modification::SetTypes(types) => set_types(chars, *types),
            Modification::AddSupertype(supertype) => {
                if !chars.supertypes.contains(supertype) {
                    chars.supertypes.push(*supertype);
                }
            }
            Modification::RemoveSupertype(supertype) => {
                chars.supertypes.retain(|held| held != supertype);
                if !chars.supertypes_removed.contains(supertype) {
                    chars.supertypes_removed.push(*supertype);
                }
            }
            Modification::AddSubtype(subtype) => {
                chars.subtypes_removed.retain(|held| held != subtype);
                if !chars.subtypes.contains(subtype) {
                    chars.subtypes.push(subtype.clone());
                }
            }
            Modification::R2051RemoveSubtype(subtype) => {
                chars.subtypes.retain(|held| held != subtype);
                if !chars.subtypes_removed.contains(subtype) {
                    chars.subtypes_removed.push(subtype.clone());
                }
            }
            Modification::SetCreatureTypes(types) => set_creature_types(chars, types),
            Modification::Cle2SetArtifactTypes(types) => cle2_set_artifact_types(chars, types),
            Modification::SetLandTypes(types) => set_land_types(chars, types),
            Modification::AddAllCreatureTypes => chars.all_creature_types = true,
            Modification::ChangeText { from, to } => {
                crate::text_change::subtypes(&mut chars.subtypes, from, to);
            }
            Modification::SetColors(colors) => chars.colors = *colors,
            Modification::AddColors(colors) => {
                chars.colors = colors
                    .iter()
                    .fold(chars.colors, mtg_core::color::ColorSet::with);
            }
            Modification::LoseAbilities => chars.abilities.clear(),
            Modification::R612TextBoxOf(text) => chars.abilities.clone_from(&text.mana),
            Modification::SetPowerToughness { power, toughness } => {
                chars.power = Some(*power);
                chars.toughness = Some(*toughness);
            }
            Modification::SetPower(power) => chars.power = Some(*power),
            Modification::SetToughness(toughness) => chars.toughness = Some(*toughness),
            Modification::ModifyPowerToughness { power, toughness } => {
                chars.power = chars.power.map(|p| p.saturating_add(*power));
                chars.toughness = chars.toughness.map(|t| t.saturating_add(*toughness));
            }
            Modification::SwitchPowerToughness => std::mem::swap(&mut chars.power, &mut chars.toughness),
            // Abilities are not part of `Characteristics` but for the plain mana abilities: `keywords_of` and
            // `ability_reader` read them off the order the effects applied in. The attack and block rules read the
            // restrictions the same way.
            // The controller is walked with the characteristics (`characteristics::walk`).
            Modification::SetController(_)
            | Modification::R612ExchangeTextBoxes
            | Modification::AddKeyword(_)
            | Modification::AddKeywords(_)
            | Modification::RemoveKeyword(_)
            | Modification::RemoveKeywordKind(_)
            | Modification::GrantText(_)
            | Modification::LockKeyword(_)
            | Modification::LoseAbility(_)
            | Modification::GrantAbility(_)
            | Modification::GainAbilities(_)
            | Modification::R114StickerAbilities(_)
            | Modification::CantAttack
            | Modification::CantAttackYou { .. }
            | Modification::R6601CantAttackPlayers { .. }
            | Modification::CantAttackOwner { .. }
            | Modification::CantBeBlockedUnlessAttackingOwner
            | Modification::CantBlock
            | Modification::R1012ControlKept
            | Modification::R3034CantBeEnchanted
            | Modification::DoesntUntap
            | Modification::R6700KeepsLastLoyalty
            | Modification::CantBeTurnedFaceUp
            | Modification::R119CantBeBeamedUp
            | Modification::CantBeBlocked
            | Modification::CantBeBlockedBy { .. }
            | Modification::CanBlockOnly { .. }
            | Modification::MinBlockers(_)
            | Modification::MaxBlockers(_)
            | Modification::BlockedByAll
            | Modification::BlocksAdditional(_)
            | Modification::Goaded { .. }
            // The plain mana abilities in `abilities` are all mana abilities, so they stay.
            | Modification::LoseAbilitiesExceptMana => {}
        }
    }
}

/// The card types, so one can be taken out of a set of them.
const CARD_TYPES: [CardType; 9] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Instant,
    CardType::Kindred,
    CardType::Land,
    CardType::Planeswalker,
    CardType::Sorcery,
];

/// Makes `types` the card types (layer 4); a creature type needs the type it is a type of (CR 205.3d), so the printed
/// ones stop counting too.
fn set_types(chars: &mut Characteristics, types: CardTypes) {
    chars.types = types;
    if !types.contains(CardType::Creature) && !types.contains(CardType::Kindred) {
        chars.subtypes.retain(|subtype| !subtype.is_creature_type());
        chars.all_creature_types = false;
        chars.creature_types_set = true;
    }
}

/// Makes `types` the only creature types (layer 4).
fn set_creature_types(chars: &mut Characteristics, types: &[Subtype]) {
    chars.subtypes.retain(|subtype| !subtype.is_creature_type());
    chars.all_creature_types = false;
    chars.creature_types_set = true;
    for subtype in types {
        if !chars.subtypes.contains(subtype) {
            chars.subtypes.push(subtype.clone());
        }
    }
}

/// Makes `types` the only artifact types (layer 4).
fn cle2_set_artifact_types(chars: &mut Characteristics, types: &[Subtype]) {
    chars.subtypes.retain(|subtype| !subtype.is_artifact_type());
    chars.artifact_types_set = true;
    for subtype in types {
        chars.subtypes_removed.retain(|held| held != subtype);
        if !chars.subtypes.contains(subtype) {
            chars.subtypes.push(subtype.clone());
        }
    }
}

/// Makes `types` the only land types (layer 4); the intrinsic mana abilities of the new types come back once the layer
/// is through (`land_types::sync`).
fn set_land_types(chars: &mut Characteristics, types: &[Subtype]) {
    chars.subtypes.retain(|subtype| !is_land_type(subtype));
    chars.land_types_set = true;
    for subtype in types {
        if !chars.subtypes.contains(subtype) {
            chars.subtypes.push(subtype.clone());
        }
    }
    if !types.is_empty() {
        chars.abilities.clear();
    }
}

/// `types` without `ty`.
pub(crate) fn without(types: CardTypes, ty: CardType) -> CardTypes {
    CARD_TYPES
        .into_iter()
        .filter(|kept| *kept != ty && types.contains(*kept))
        .collect()
}

/// The turn number an effect of `duration` that `controller` controls records as it begins now: the current turn, but for
/// "until your next end step" begun before the end step of the controller's own turn the one before, so that the end step of
/// this turn is the one it lasts until, and for "until its controller's next combat phase ends" begun before attackers are
/// declared in that player's own turn the one before, so that this turn's combat is the one.
pub(crate) fn began_turn(state: &GameState, duration: &Duration, controller: PlayerId) -> u32 {
    let turn = state.turn();
    let before_end = state.is_active(controller) && turn.step() < Step::End;
    let before_attacks = state.is_active(controller) && turn.step() < Step::DeclareAttackers;
    if (*duration == Duration::UntilYourNextEndStep && before_end)
        || (*duration == Duration::R513UntilNextEndStep && turn.step() < Step::End)
        || (*duration == Duration::UntilItsControllersNextCombatEnds && before_attacks)
    {
        turn.number().saturating_sub(1)
    } else {
        turn.number()
    }
}

/// The duration an effect begins with: "that combat phase" (`R109ThatCombat(0)`) names the combat phase added last this turn.
pub(crate) fn r109_mark_duration(state: &GameState, duration: &Duration) -> Duration {
    match duration {
        Duration::R109ThatCombat(0) => Duration::R109ThatCombat(state.turn().r109_latest_mark()),
        other => other.clone(),
    }
}

/// Whether an effect of `duration` applies now as far as its combat phase goes: one that lasts during an added combat phase
/// applies only while that phase is under way; every other duration applies at any time.
pub(crate) fn r109_in_that_combat(state: &GameState, duration: &Duration) -> bool {
    match duration {
        Duration::R109ThatCombat(mark) => *mark != 0 && state.turn().r109_combat_mark() == *mark,
        _ => true,
    }
}

/// Whether a turn of `controller` may still come for an effect that began in turn `began`: that of a player who left the
/// game lasts until the turn would have begun (CR 800.4m).
fn awaits(state: &GameState, controller: PlayerId, began: u32) -> bool {
    state.is_alive(controller) || !state.turn().passed_since(controller, began)
}

/// Whether an effect of a spell or ability that `controller` controlled, made by `source` in turn `began`, still lasts
/// in `state` by its duration (CR 611.2): the one rule for the durations of continuous effects and of rules.
#[allow(clippy::too_many_lines)]
pub(crate) fn lasts(
    state: &GameState,
    duration: &Duration,
    began: u32,
    controller: PlayerId,
    source: Option<ObjectRef>,
) -> bool {
    let turn = state.turn();
    match duration {
        // `UntilEndOfTurn` ends with the cleanup step, which logs the expiry (CR 514.2); `UntilEndOfYourNextTurn` ends
        // the same way, in the cleanup step of the next turn its controller has.
        // `NextUntapStep` ends with the untap step that the permanent it holds down would untap in (`c7_untap`).
        // `UntilTurnSkipped` ends with the turn it skips (`prohibit::skipped_turn_rules`).
        Duration::UntilEndOfTurn
        | Duration::Forever
        // A payment ends it (`e15g_paid.rs`).
        | Duration::UntilPaid(_)
        | Duration::NextUntapStep
        | Duration::UntilTurnSkipped
        // The next rule of its source ends it (`RuleEffect::ended`).
        | Duration::Clread17UntilExilesAnother
        // `UntilSkipped` ends with the step or combat it skips (`rmt3_skips`).
        | Duration::UntilSkipped
        | Duration::UntilSkippedThisTurn
        // `TheirNextTurn` ends with the first later turn of the player it names (`r377_skips`), and applies only from a
        // later turn on (`r377_waits`).
        | Duration::TheirNextTurn
        // An effect or rule that follows its objects' tapped state reads its own record (`r5509_stays_tapped`).
        | Duration::WhileTapped
        // `UntilCreatureSpellCast` reads the effect's own timestamp (`lasts_by`).
        | Duration::UntilCreatureSpellCast
        // `UntilEndOfTurnOrRolled` ends with the cleanup step or a roll after its own timestamp (`lasts_by`).
        | Duration::UntilEndOfTurnOrRolled(_)
        // Until the end of a named player's next turn lasts a delayed trigger (`triggers/delayed.rs`), and a rule as that
        // player's own next turn (`resolve/prim/rule.rs`).
        | Duration::R6700UntilEndOfTheirNextTurn(_)
        | Duration::R122WhilePlayerHasCounter(..)
        // The condition of `R113While` is read by the housekeeping (`ContinuousEffect::ended`), outside the layers.
        | Duration::R113While(_)
        // Whether the card is still on top is read by the rule itself (`RuleEffect::ended`).
        | Duration::R611WhileOnTop(_) => true,
        // `DuringItsControllersNextTurn` is begun for the player whose turn it waits for (`continuous.rs`).
        Duration::UntilEndOfYourNextTurn | Duration::DuringItsControllersNextTurn => {
            awaits(state, controller, began)
        }
        // Begun before the end step of its controller's own turn, it carries the turn before (`began_turn`), so that end step ends it.
        // A rule until that player's next end step is begun for that player as this (`resolve/prim/rule.rs`).
        Duration::UntilYourNextEndStep | Duration::R113UntilTheirNextEndStep => {
            awaits(state, controller, began)
                && !(turn.number() > began
                    && state.is_active(controller)
                    && turn.step() >= Step::End)
        }
        // Begun before this turn's end step, it carries the turn before (`began_turn`), so that end step ends it.
        Duration::R513UntilNextEndStep => !(turn.number() > began && turn.step() >= Step::End),
        Duration::Clread23UntilEndOfNextTurn => turn.number() <= began.saturating_add(1),
        Duration::UntilEndOfCombat => turn.number() == began && turn.step() <= Step::EndCombat,
        // It applies only while its combat phase is under way (`r109_in_that_combat`) and ends with the turn.
        Duration::R109ThatCombat(_) => turn.number() == began,
        // `UntilItsControllersNextCombatEnds` is begun for the player who controls the creature (`prim/rule.rs`), and the
        // turn before when begun before their attackers are declared (`began_turn`).
        Duration::UntilEndOfCombatOnYourNextTurn | Duration::UntilItsControllersNextCombatEnds => {
            awaits(state, controller, began)
                && !(turn.number() > began
                    && state.is_active(controller)
                    && turn.step() > Step::EndCombat)
        }
        // Begun for the player who controls the permanent (`continuous.rs`): their next untap step opens their next turn.
        // A rule that lasts until that player's next turn is begun for that player (`resolve/prim/rule.rs`).
        Duration::UntilYourNextTurn
        | Duration::UntilItsControllersNextUntapStep
        | Duration::UntilTheirNextTurn => {
            awaits(state, controller, began) && !(turn.number() != began && state.is_active(controller))
        }
        // It lasts through the untap step of that turn and ends as its upkeep begins.
        Duration::UntilYourNextUpkeep => {
            awaits(state, controller, began)
                && !(turn.number() != began
                    && state.is_active(controller)
                    && turn.step() >= Step::Upkeep)
        }
        // It lasts through the upkeep of that turn and ends as the next step begins.
        Duration::UntilEndOfYourNextUpkeep => {
            awaits(state, controller, began)
                && !(turn.number() != began
                    && state.is_active(controller)
                    && turn.step() > Step::Upkeep)
        }
        Duration::WhileSourceOnBattlefield | Duration::Ce7UntilSourceLeaves => source.is_some_and(|source| {
            state
                .object(source.id)
                .is_some_and(|o| o.counter() == source.counter && o.zone().is_permanent_zone())
        }),
        // "For as long as ~ remains tapped" (CR 611.2b): the housekeeping that follows the untap removes the effect at once,
        // so tapping the source again does not bring it back.
        Duration::WhileSourceTapped => source.is_some_and(|source| {
            state.object(source.id).is_some_and(|o| {
                o.counter() == source.counter
                    && o.zone() == Zone::Battlefield
                    && o.permanent().is_some_and(PermanentState::tapped)
            })
        }),
        // The control of the source is derived by the layers. The pass that decides which effects apply asks only that the
        // source is there (`lasts_before_control`) and checks the control itself after the control layer, so this full
        // check is for everything outside that pass.
        Duration::WhileYouControlSourceTapped => {
            lasts(
                state,
                &Duration::WhileSourceTapped,
                began,
                controller,
                source,
            ) && lasts(
                state,
                &Duration::WhileYouControlSource,
                began,
                controller,
                source,
            )
        }
        Duration::WhileYouControlSource => {
            lasts(
                state,
                &Duration::WhileSourceOnBattlefield,
                began,
                controller,
                source,
            ) && phased_in(state, source)
                && source.is_some_and(|source| {
                crate::characteristics::controller_of(state, source.id) == Some(controller)
            })
        }
        // Only an exile lasts until an opponent becomes the monarch (a card in exile waits, `exile_return.rs`); no continuous
        // effect does.
        // Only a continuous effect that names its objects follows a counter on them (`ContinuousEffect::holds_counter`).
        // An effect that follows Auras on its objects or a player fixed as it began reads its own record (`lasts_by`);
        // only a copy effect lasts while its source stays attached (`copies::C10XpCopyEnds::Unattached`).
        Duration::UntilOpponentBecomesMonarch
        | Duration::WhileHasCounter(_)
        | Duration::WhileEnchanted
        | Duration::WhileMonarch(_)
        | Duration::R6112bWhileAttached(_)
        | Duration::WhileSourceAttached => false,
        Duration::UntilCastFromExile => !source.is_some_and(|source| cast_from_exile(state, source)),
    }
}

/// Whether the source is not phased out: an effect that lasts "for as long as you control ~" can't see a permanent that is,
/// and ends (CR 702.26f).
pub(crate) fn phased_in(state: &GameState, source: Option<ObjectRef>) -> bool {
    source.is_none_or(|source| !crate::phasing::is_phased_out(state, source.id))
}

/// Whether the card `source` named became a card in exile with its next zone change and a spell cast from there with the
/// one after (CR 400.7): a card that left exile another way is another object, so a later cast does not count. The
/// housekeeping before the next priority removes the effect while the spell is still on the stack.
fn cast_from_exile(state: &GameState, source: ObjectRef) -> bool {
    state.object(source.id).is_some_and(|card| {
        card.counter() == source.counter.wrapping_add(2)
            && card
                .cast_record()
                .is_some_and(|(from, _)| from == mtg_cards::refs::ZoneKind::Exile)
    })
}

/// Whether an effect of the given duration ends with the cleanup step of the turn that is ending (CR 514.2): "until end
/// of turn", or "until the end of your next turn" when this is the controller's first turn after the one it began in.
pub(crate) fn ends_with_turn(
    state: &GameState,
    duration: &Duration,
    began: u32,
    controller: PlayerId,
) -> bool {
    let turn = state.turn();
    match duration {
        Duration::UntilEndOfTurn
        | Duration::UntilSkippedThisTurn
        | Duration::R109ThatCombat(_)
        | Duration::R611WhileOnTop(_)
        | Duration::UntilEndOfTurnOrRolled(_) => true,
        Duration::UntilEndOfYourNextTurn | Duration::DuringItsControllersNextTurn => {
            turn.number() > began && state.is_active(controller)
        }
        _ => false,
    }
}

/// A continuous effect from a resolved spell or ability (CR 611): characteristics are always derived from these.
///
/// An effect that came from a spell or ability names the objects it changes when it begins (CR 611.2c) and keeps
/// its place in the timestamp order for as long as it lasts (CR 613.7).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ContinuousEffect {
    /// Unique id.
    pub id: EffectId,
    /// Layer it applies in; always `modification.layer()`, and none for a restriction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub layer: Option<Layer>,
    /// Affected objects.
    pub selector: Selector,
    /// The change.
    pub modification: Modification,
    /// How long it lasts.
    pub duration: Duration,
    /// Order of creation; later effects apply after earlier ones within a layer.
    pub timestamp: u64,
    /// The object whose spell or ability created it, as it was then; `WhileSourceOnBattlefield` follows this object.
    pub source: Option<ObjectRef>,
    /// Who controlled that spell or ability: whose next turn `UntilYourNextTurn` waits for; for
    /// `DuringItsControllersNextTurn`, the controller of the objects as it began, whose next turn it applies in.
    pub controller: PlayerId,
    /// The number of the turn it began in, which `UntilEndOfCombat` and `UntilYourNextTurn` measure from.
    pub turn: u32,
    /// The player a `WhileMonarch` effect follows, fixed as it began; none for any other duration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub anchor: Option<PlayerId>,
    /// Made with the move that put the object onto the battlefield (`Destination::R6502BattlefieldAs`): it changes the
    /// object on the battlefield only, so a card the move sent elsewhere instead stays as its card prints.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub entering: bool,
    /// What the move that put the card onto the battlefield face down says it is ("They're 2/2 Cyberman artifact
    /// creatures"): it ends as the permanent is turned face up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub face_down: bool,
}

/// The effects that `made` overwrites wholly, which can go as it begins (CR 613.7: of two effects that set the same
/// thing in the same layer the later timestamp wins): each lasts forever from the same source for the same objects, sets
/// the same characteristic to the same value, and has no later effect in its layer on those objects, so nothing sees or
/// changes what it set. A "becomes" ability activated again and again leaves one effect, not one for each use.
pub(crate) fn overwritten_by(
    effects: &[ContinuousEffect],
    made: &ContinuousEffect,
) -> Vec<EffectId> {
    if made.duration != Duration::Forever || !made.modification.sets_absolutely() {
        return Vec::new();
    }
    effects
        .iter()
        .filter(|old| {
            old.duration == Duration::Forever
                && old.source == made.source
                && old.controller == made.controller
                && old.anchor == made.anchor
                && old.layer == made.layer
                && old.selector == made.selector
                && old.modification == made.modification
                && !effects.iter().any(|later| {
                    later.layer == old.layer
                        && later.timestamp > old.timestamp
                        && !later.selector.apart_from(&old.selector)
                })
        })
        .map(|old| old.id)
        .collect()
}

impl ContinuousEffect {
    /// Builds an effect with no source, deriving its layer from the modification; it began in no turn and belongs to
    /// the first seat until [`begun`](Self::begun) says otherwise.
    pub fn new(
        id: EffectId,
        selector: Selector,
        modification: Modification,
        duration: Duration,
        timestamp: u64,
    ) -> Self {
        ContinuousEffect {
            id,
            layer: modification.layer(),
            selector,
            modification,
            duration,
            timestamp,
            source: None,
            controller: PlayerId(0),
            turn: 0,
            anchor: None,
            entering: false,
            face_down: false,
        }
    }

    /// The same effect created by a spell or ability of `source`.
    #[must_use]
    pub fn from_source(mut self, source: ObjectRef) -> Self {
        self.source = Some(source);
        self
    }

    /// The same effect, following `player` for a `WhileMonarch` duration.
    #[must_use]
    pub fn anchored(mut self, player: Option<PlayerId>) -> Self {
        self.anchor = player;
        self
    }

    /// The same effect, begun in turn `turn` for `controller`.
    #[must_use]
    pub fn begun(mut self, controller: PlayerId, turn: u32) -> Self {
        self.controller = controller;
        self.turn = turn;
        self
    }

    /// Whether the effect still applies in `state`: its duration has not ended and an object it names is still the
    /// object it named. An effect that does not stops applying at once; the `EffectExpired` event only removes it.
    pub fn is_active(&self, state: &GameState) -> bool {
        !self.run_out(state) && self.in_its_turn(state)
    }

    /// Whether the effect has ended for good, so housekeeping removes it: its duration has run out, an object it names
    /// is gone, or the condition it lasts while no longer holds (`Duration::R113While`). An effect that waits for its
    /// turn has not ended.
    pub fn ended(&self, state: &GameState) -> bool {
        self.run_out(state) || self.r113_condition_failed(state)
    }

    /// [`ended`](Self::ended) without reading the condition of `Duration::R113While`: the layers ask this while they
    /// derive the characteristics the condition reads, so the housekeeping that follows each batch ends it instead.
    fn run_out(&self, state: &GameState) -> bool {
        !self.lasts_by(state, &self.duration)
            || !self.sees_its_source(state)
            || self.spent(state)
            || self.gives_control_to_a_player_who_left(state)
    }

    /// Whether the condition of a `Duration::R113While` effect fails for one of the objects it names (CR 611.2b), read
    /// with that object as `Affected`; a condition that cannot be read fails.
    fn r113_condition_failed(&self, state: &GameState) -> bool {
        let Duration::R113While(condition) = &self.duration else {
            return false;
        };
        let Some(source) = self.source else {
            return true;
        };
        let named: &[ObjectRef] = match &self.selector {
            Selector::Objects(named) => named,
            Selector::AllCreatures | Selector::CreaturesControlledBy(_) | Selector::Arriving(_) => {
                &[]
            }
        };
        named.iter().any(|object| {
            let flag = std::cell::Cell::new(false);
            let mut scope = crate::resolve::Scope::announcing(state, self.controller, source);
            scope.affected = Some((*object, &flag));
            !scope.holds(condition).unwrap_or(false)
        })
    }

    /// Whether it is the turn the effect applies in: for `DuringItsControllersNextTurn`, the next turn of the player it
    /// was begun for; any turn for the other durations.
    fn in_its_turn(&self, state: &GameState) -> bool {
        if !r109_in_that_combat(state, &self.duration) {
            return false;
        }
        self.duration != Duration::DuringItsControllersNextTurn
            || (state.is_active(self.controller) && state.turn().number() > self.turn)
    }

    /// [`is_active`](Self::is_active) without asking who controls the source of a "for as long as you control ~" effect:
    /// the layers answer that themselves after the control layer, so asking them here would be circular.
    pub(crate) fn is_active_before_control(&self, state: &GameState) -> bool {
        let duration = match &self.duration {
            Duration::WhileYouControlSource => &Duration::WhileSourceOnBattlefield,
            Duration::WhileYouControlSourceTapped => &Duration::WhileSourceTapped,
            other => other,
        };
        self.lasts_by(state, duration)
            && self.sees_its_source(state)
            && !self.spent(state)
            && !self.gives_control_to_a_player_who_left(state)
            && self.in_its_turn(state)
    }

    /// Whether an effect that lasts "for as long as" its source stays, stays tapped or stays under a player's control can
    /// see it: one that is phased out it can't, and it ends (CR 702.26f). An effect on the source itself phases with it.
    fn sees_its_source(&self, state: &GameState) -> bool {
        let follows = matches!(
            self.duration,
            Duration::WhileSourceOnBattlefield
                | Duration::WhileSourceTapped
                | Duration::WhileYouControlSource
                | Duration::WhileYouControlSourceTapped
        );
        let on_itself = matches!(&self.selector, Selector::Objects(named)
            if named.iter().all(|object| Some(*object) == self.source));
        !follows || on_itself || phased_in(state, self.source)
    }

    /// Whether `duration` has not run out for this effect: the one rule for every duration, and for a counter the
    /// objects the effect names.
    fn lasts_by(&self, state: &GameState, duration: &Duration) -> bool {
        match duration {
            Duration::WhileHasCounter(kind) => self.holds_counter(state, kind),
            Duration::WhileEnchanted => self.stays_enchanted(state),
            Duration::R6112bWhileAttached(by) => self.r6112b_stays_attached(state, by),
            Duration::WhileTapped => match &self.selector {
                Selector::Objects(named) => r5509_stays_tapped(state, named),
                Selector::AllCreatures
                | Selector::CreaturesControlledBy(_)
                | Selector::Arriving(_) => false,
            },
            Duration::WhileMonarch(_) => self.anchor.is_some() && state.monarch == self.anchor,
            Duration::UntilCreatureSpellCast => {
                !crate::r5512_until_cast::r5512_creature_cast_since(state, self.timestamp)
            }
            Duration::UntilEndOfTurnOrRolled(number) => {
                !crate::r6401_history::r6401_rolled_since(state, *number, self.timestamp)
            }
            other => lasts(state, other, self.turn, self.controller, self.source),
        }
    }

    /// Whether every object the effect names is still the object it named, on the battlefield, with a counter of the
    /// kind (CR 611.2b); an effect of a group, which names no object, never follows a counter.
    fn holds_counter(&self, state: &GameState, kind: &CounterKind) -> bool {
        match &self.selector {
            Selector::Objects(named) => named.iter().all(|r| {
                state.object(r.id).is_some_and(|o| {
                    o.counter() == r.counter
                        && o.zone() == Zone::Battlefield
                        && o.permanent().is_some_and(|p| p.counters_of(kind) > 0)
                })
            }),
            Selector::AllCreatures | Selector::CreaturesControlledBy(_) | Selector::Arriving(_) => {
                false
            }
        }
    }

    /// Whether every object the effect names is still the object it named, on the battlefield, with an Aura attached
    /// (CR 303.4); an effect of a group never follows Auras.
    fn stays_enchanted(&self, state: &GameState) -> bool {
        match &self.selector {
            Selector::Objects(named) => named.iter().all(|r| {
                state
                    .object(r.id)
                    .is_some_and(|o| o.counter() == r.counter && o.zone() == Zone::Battlefield)
                    && state.attachments_of(r.id).into_iter().any(|id| {
                        // Read from the card (or the copy it shows), not the layers, which call this as they apply.
                        state.object(id).is_some_and(|aura| {
                            aura.bestowed() || aura.card().subtypes.iter().any(|s| s.0 == "Aura")
                        })
                    })
            }),
            Selector::AllCreatures | Selector::CreaturesControlledBy(_) | Selector::Arriving(_) => {
                false
            }
        }
    }

    /// Whether the attachment an `R6112bWhileAttached` effect follows, fixed as the object it was when the effect began
    /// (`Ref::R111Object`), is still on the battlefield attached to every object the effect names (CR 611.2b); an
    /// effect of a group, or one whose attachment was never fixed, follows none.
    fn r6112b_stays_attached(&self, state: &GameState, by: &mtg_cards::refs::Ref) -> bool {
        let mtg_cards::refs::Ref::R111Object(attachment) = by else {
            return false;
        };
        match &self.selector {
            Selector::Objects(named) => named.iter().all(|r| {
                state
                    .object(r.id)
                    .is_some_and(|o| o.counter() == r.counter && o.zone() == Zone::Battlefield)
                    && state.attachments_of(r.id).contains(attachment)
            }),
            Selector::AllCreatures | Selector::CreaturesControlledBy(_) | Selector::Arriving(_) => {
                false
            }
        }
    }

    /// Whether the effect gives control to a player who has left the game, which ends it (CR 800.4).
    fn gives_control_to_a_player_who_left(&self, state: &GameState) -> bool {
        matches!(self.modification, Modification::SetController(who) if !state.is_alive(who))
    }

    /// Whether every object the effect names has become a new object or is gone, so it can never change anything again.
    fn spent(&self, state: &GameState) -> bool {
        match &self.selector {
            Selector::Objects(named) => named
                .iter()
                .all(|r| state.object(r.id).is_none_or(|o| o.counter() != r.counter)),
            Selector::AllCreatures | Selector::CreaturesControlledBy(_) | Selector::Arriving(_) => {
                false
            }
        }
    }
}

/// When a permanent spell has resolved (`resolved`), moves the effects that name it to the permanent it became: it is the
/// same object for what was done to it on the stack (CR 400.7, 608.3).
pub(crate) fn follow_spell(effects: &mut [ContinuousEffect], entered: ObjectRef, resolved: bool) {
    if !resolved {
        return;
    }
    let spell = ObjectRef {
        id: entered.id,
        counter: entered.counter.saturating_sub(1),
    };
    for effect in effects {
        if let Selector::Objects(named) = &mut effect.selector {
            for reference in named.iter_mut().filter(|r| **r == spell) {
                *reference = entered;
            }
        }
    }
}

/// Whether every object named is still the object it named, on the battlefield and tapped ("for as long as it remains
/// tapped").
pub(crate) fn r5509_stays_tapped(state: &GameState, named: &[ObjectRef]) -> bool {
    !named.is_empty()
        && named.iter().all(|r| {
            state.object(r.id).is_some_and(|o| {
                o.counter() == r.counter
                    && o.zone() == Zone::Battlefield
                    && o.permanent().is_some_and(|p| p.tapped)
            })
        })
}

#[cfg(test)]
mod overwritten;

#[cfg(test)]
mod tests {
    //! Goal: an effect applies while its duration lasts and no longer, each duration ends by its own rule (end of turn by the cleanup step's event, end of combat by the step, "your next turn" by the controller's turn, "while the source stays" by that very object, for ever not at all), and an effect that names objects is spent when none of them is the object it named.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::events::{Event, ZoneCause};
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::player::LossReason;
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    #[rstest]
    #[case::while_it_stays(Duration::WhileSourceOnBattlefield, false, true)]
    #[case::until_it_leaves(Duration::Ce7UntilSourceLeaves, false, false)]
    #[case::while_you_control_it(Duration::WhileYouControlSource, false, true)]
    #[case::about_itself_it_phases_along(Duration::WhileSourceOnBattlefield, true, false)]
    #[case::for_ever(Duration::Forever, false, false)]
    fn an_effect_that_follows_its_source_ends_for_good_as_that_phases_out(
        #[case] duration: Duration,
        #[case] on_itself: bool,
        #[case] ends: bool,
    ) {
        let board = vec![creature("Source", 1, 1), creature("Wolf", 1, 1)];
        let mut game = state(vec![vec![], vec![]], vec![board, vec![]]);
        let [source, other] = [0, 1].map(|at| {
            let id = game.zone(Zone::Battlefield)[at];
            game.object(id).unwrap().reference()
        });
        let effect = ContinuousEffect {
            source: Some(source),
            selector: Selector::Objects(vec![if on_itself { source } else { other }]),
            ..effect(&game, duration, ME)
        };
        assert!(!effect.ended(&game));
        let out = Event::PermanentPhasedOut {
            object: source.id,
            controller: ME,
            indirect: false,
            until: None,
            tapped: false,
            r112_visit: None,
        };
        apply_event(&mut game, &out).unwrap();
        assert_eq!(effect.ended(&game), ends);
    }

    /// Artifact types set in place of the others (CR 205.1a): the artifact types printed or added before are gone, those
    /// added later stay, and no creature or enchantment type moves.
    #[rstest]
    fn cle2_artifact_types_replace_only_artifact_types(
        #[values(&["Equipment"], &["Clue", "Food"], &["Golem"], &["Shapeshifter", "Vehicle"], &["Aura"])]
        printed: &[&str],
        #[values(&["Vehicle"], &["Treasure"], &["Equipment", "Food"])] set: &[&str],
        #[values(None, Some("Map"))] later: Option<&str>,
    ) {
        let kinds = |names: &[&str]| names.iter().map(|name| Subtype((*name).into())).collect();
        let (printed, set): (Vec<Subtype>, Vec<Subtype>) = (kinds(printed), kinds(set));
        let mut chars = Characteristics {
            types: [
                CardType::Artifact,
                CardType::Creature,
                CardType::Enchantment,
            ]
            .into_iter()
            .collect(),
            subtypes: printed.clone(),
            ..Characteristics::empty()
        };
        cle2_set_artifact_types(&mut chars, &set);
        chars
            .subtypes
            .extend(later.map(|name| Subtype(name.into())));
        for name in [
            "Equipment",
            "Clue",
            "Food",
            "Golem",
            "Shapeshifter",
            "Vehicle",
            "Aura",
            "Treasure",
            "Map",
        ] {
            let kind = Subtype(name.into());
            let expected = if kind.is_artifact_type() {
                set.contains(&kind) || later == Some(name)
            } else {
                printed.contains(&kind)
            };
            assert_eq!(
                chars.has_subtype(&printed, &kind),
                expected,
                "{name}: {chars:?}"
            );
        }
    }

    fn game() -> GameState {
        state(
            vec![vec![], vec![]],
            vec![
                vec![creature("Source", 1, 1), creature("Wolf", 2, 2)],
                vec![creature("Bear", 2, 2)],
            ],
        )
    }

    fn named(game: &GameState, name: &str) -> ObjectRef {
        game.objects()
            .find(|o| o.card().name == name)
            .map(GameObject::reference)
            .unwrap()
    }

    /// An effect of `controller` that began in turn 3, on the Wolf, with the Source as its source.
    fn effect(game: &GameState, duration: Duration, controller: PlayerId) -> ContinuousEffect {
        ContinuousEffect::new(
            EffectId(0),
            Selector::Objects(vec![named(game, "Wolf")]),
            Modification::ModifyPowerToughness {
                power: 1,
                toughness: 1,
            },
            duration,
            0,
        )
        .from_source(named(game, "Source"))
        .begun(controller, 3)
    }

    fn at(game: &mut GameState, number: u32, active: PlayerId, step: Step) {
        game.turn.number = number;
        game.turn.active = active;
        game.turn.step = step;
    }

    fn leaves(game: &mut GameState, object: ObjectRef) {
        let owner = game.object(object.id).unwrap().owner();
        let event = Event::ZoneChanged {
            object: object.id,
            from: Zone::Battlefield,
            to: Zone::Graveyard(owner),
            cause: ZoneCause::Moved,
        };
        apply_event(game, &event).unwrap();
    }

    #[rstest]
    #[case::end_of_turn_ends_by_event_not_by_state(Duration::UntilEndOfTurn, (3, ME, Step::End), true)]
    #[case::end_of_turn_stays_until_the_cleanup_event(Duration::UntilEndOfTurn, (4, FOE, Step::Main1), true)]
    #[case::forever(Duration::Forever, (9, FOE, Step::Main2), true)]
    #[case::combat_before_it(Duration::UntilEndOfCombat, (3, ME, Step::Main1), true)]
    #[case::combat_through_damage(Duration::UntilEndOfCombat, (3, ME, Step::CombatDamage), true)]
    #[case::combat_to_its_last_step(Duration::UntilEndOfCombat, (3, ME, Step::EndCombat), true)]
    #[case::combat_after_it(Duration::UntilEndOfCombat, (3, ME, Step::Main2), false)]
    #[case::combat_of_another_turn(Duration::UntilEndOfCombat, (4, FOE, Step::Main1), false)]
    #[case::your_turn_still_going(Duration::UntilYourNextTurn, (3, ME, Step::End), true)]
    #[case::your_turn_when_another_seat_plays(Duration::UntilYourNextTurn, (4, FOE, Step::Main1), true)]
    #[case::your_turn_when_it_comes_again(Duration::UntilYourNextTurn, (5, ME, Step::Upkeep), false)]
    #[case::your_upkeep_in_the_turn_it_began(Duration::UntilYourNextUpkeep, (3, ME, Step::End), true)]
    #[case::your_upkeep_when_another_seat_plays(Duration::UntilYourNextUpkeep, (4, FOE, Step::Upkeep), true)]
    #[case::your_upkeep_through_your_untap_step(Duration::UntilYourNextUpkeep, (5, ME, Step::Untap), true)]
    #[case::your_upkeep_when_it_begins(Duration::UntilYourNextUpkeep, (5, ME, Step::Upkeep), false)]
    #[case::your_upkeep_after_it(Duration::UntilYourNextUpkeep, (5, ME, Step::Main1), false)]
    #[case::r5501_end_of_upkeep_in_the_turn_it_began(Duration::UntilEndOfYourNextUpkeep, (3, ME, Step::End), true)]
    #[case::r5501_end_of_upkeep_in_another_seats_upkeep(Duration::UntilEndOfYourNextUpkeep, (4, FOE, Step::Draw), true)]
    #[case::r5501_end_of_upkeep_through_your_next_upkeep(Duration::UntilEndOfYourNextUpkeep, (5, ME, Step::Upkeep), true)]
    #[case::r5501_end_of_upkeep_after_it(Duration::UntilEndOfYourNextUpkeep, (5, ME, Step::Draw), false)]
    #[case::source_stays(Duration::WhileSourceOnBattlefield, (3, ME, Step::Main1), true)]
    #[case::source_has_not_left(Duration::Ce7UntilSourceLeaves, (3, ME, Step::Main1), true)]
    #[case::the_end_of_your_next_turn_in_the_turn_it_began(Duration::UntilEndOfYourNextTurn, (3, ME, Step::End), true)]
    #[case::the_end_of_your_next_turn_in_another_seats_turn(Duration::UntilEndOfYourNextTurn, (4, FOE, Step::Main1), true)]
    #[case::the_end_of_your_next_turn_in_that_turn(Duration::UntilEndOfYourNextTurn, (5, ME, Step::Main2), true)]
    #[case::r306c_next_combat_in_the_turn_it_began(Duration::UntilEndOfCombatOnYourNextTurn, (3, ME, Step::End), true)]
    #[case::r306c_next_combat_in_another_seats_turn(Duration::UntilEndOfCombatOnYourNextTurn, (4, FOE, Step::Main2), true)]
    #[case::r306c_next_combat_through_its_last_step(Duration::UntilEndOfCombatOnYourNextTurn, (5, ME, Step::EndCombat), true)]
    #[case::r306c_next_combat_after_it(Duration::UntilEndOfCombatOnYourNextTurn, (5, ME, Step::Main2), false)]
    fn each_duration_lasts_as_long_as_its_rule_says(
        #[case] duration: Duration,
        #[case] now: (u32, PlayerId, Step),
        #[case] active: bool,
    ) {
        let mut game = game();
        let effect = effect(&game, duration, ME);
        at(&mut game, now.0, now.1, now.2);
        assert_eq!(effect.is_active(&game), active);
    }

    #[rstest]
    #[case::before_the_end_step_of_your_turn(
        (3, ME, Step::Main1), (3, ME, Step::Main2), true
    )]
    #[case::until_that_end_step((3, ME, Step::Main1), (3, ME, Step::End), false)]
    #[case::not_back_in_that_turn((3, ME, Step::Main1), (3, ME, Step::Cleanup), false)]
    #[case::begun_in_the_end_step_it_waits_for_the_next_one(
        (3, ME, Step::End), (3, ME, Step::Cleanup), true
    )]
    #[case::then_through_the_other_turn((3, ME, Step::End), (4, FOE, Step::End), true)]
    #[case::before_the_next_end_step((3, ME, Step::End), (5, ME, Step::Main1), true)]
    #[case::the_next_end_step((3, ME, Step::End), (5, ME, Step::End), false)]
    #[case::begun_in_another_turn_through_it((4, FOE, Step::Main1), (4, FOE, Step::End), true)]
    #[case::begun_in_another_turn_to_your_end_step((4, FOE, Step::Main1), (5, ME, Step::End), false)]
    fn until_your_next_end_step_is_the_first_end_step_of_yours_after_it_begins(
        #[case] began: (u32, PlayerId, Step),
        #[case] now: (u32, PlayerId, Step),
        #[case] active: bool,
    ) {
        let mut game = game();
        at(&mut game, began.0, began.1, began.2);
        let turn = began_turn(&game, &Duration::UntilYourNextEndStep, ME);
        let effect = effect(&game, Duration::UntilYourNextEndStep, ME).begun(ME, turn);
        at(&mut game, now.0, now.1, now.2);
        assert_eq!(effect.is_active(&game), active);
    }

    #[rstest]
    #[case::r5502_begun_on_another_turn_through_their_combat((4, FOE, Step::Main1), (5, ME, Step::EndCombat), true)]
    #[case::r5502_begun_on_another_turn_after_their_combat((4, FOE, Step::Main1), (5, ME, Step::Main2), false)]
    #[case::r5502_another_seats_combat((4, FOE, Step::Main1), (4, FOE, Step::Main2), true)]
    #[case::r5502_begun_before_their_attacks_this_combat((3, ME, Step::BeginCombat), (3, ME, Step::CombatDamage), true)]
    #[case::r5502_begun_before_their_attacks_after_it((3, ME, Step::Main1), (3, ME, Step::Main2), false)]
    #[case::r5502_begun_after_their_attacks_waits((3, ME, Step::CombatDamage), (3, ME, Step::End), true)]
    #[case::r5502_begun_after_their_attacks_through_the_next((3, ME, Step::Main2), (5, ME, Step::DeclareAttackers), true)]
    #[case::r5502_begun_after_their_attacks_ends_after_the_next((3, ME, Step::Main2), (5, ME, Step::Main2), false)]
    fn r5502_until_its_controllers_next_combat_ends(
        #[case] began: (u32, PlayerId, Step),
        #[case] now: (u32, PlayerId, Step),
        #[case] active: bool,
    ) {
        let duration = Duration::UntilItsControllersNextCombatEnds;
        let mut game = game();
        at(&mut game, began.0, began.1, began.2);
        let turn = began_turn(&game, &duration, ME);
        at(&mut game, now.0, now.1, now.2);
        assert_eq!(lasts(&game, &duration, turn, ME, None), active);
    }

    #[rstest]
    #[case::r513_this_turns_end_step_waits((3, ME, Step::Main1), (3, ME, Step::Main2), true)]
    #[case::r513_this_turns_end_step_ends_it((3, ME, Step::Main1), (3, ME, Step::End), false)]
    #[case::r513_another_seats_end_step_ends_it((4, FOE, Step::Main1), (4, FOE, Step::End), false)]
    #[case::r513_begun_in_an_end_step_lasts_through_it((3, ME, Step::End), (3, ME, Step::Cleanup), true)]
    #[case::r513_begun_in_an_end_step_through_the_next_turn((3, ME, Step::End), (4, FOE, Step::Main2), true)]
    #[case::r513_begun_in_an_end_step_ends_at_the_next((3, ME, Step::End), (4, FOE, Step::End), false)]
    fn r513_until_the_next_end_step_of_any_player(
        #[case] began: (u32, PlayerId, Step),
        #[case] now: (u32, PlayerId, Step),
        #[case] active: bool,
    ) {
        let duration = Duration::R513UntilNextEndStep;
        let mut game = game();
        at(&mut game, began.0, began.1, began.2);
        let turn = began_turn(&game, &duration, ME);
        at(&mut game, now.0, now.1, now.2);
        assert_eq!(lasts(&game, &duration, turn, ME, None), active);
    }

    #[rstest]
    #[case::end_of_turn_in_the_turn(Duration::UntilEndOfTurn, (3, ME), true)]
    #[case::end_of_turn_in_a_later_turn(Duration::UntilEndOfTurn, (4, FOE), true)]
    #[case::forever(Duration::Forever, (3, ME), false)]
    #[case::your_next_turn_begins_ends_nothing_at_cleanup(Duration::UntilYourNextTurn, (5, ME), false)]
    #[case::the_turn_it_began_in(Duration::UntilEndOfYourNextTurn, (3, ME), false)]
    #[case::another_seats_turn(Duration::UntilEndOfYourNextTurn, (4, FOE), false)]
    #[case::your_next_turn(Duration::UntilEndOfYourNextTurn, (5, ME), true)]
    #[case::a_later_turn_of_yours(Duration::UntilEndOfYourNextTurn, (7, ME), true)]
    #[case::the_turn_after_yours(Duration::UntilEndOfYourNextTurn, (6, FOE), false)]
    fn the_cleanup_of_a_turn_ends_the_durations_that_end_with_it(
        #[case] duration: Duration,
        #[case] now: (u32, PlayerId),
        #[case] ends: bool,
    ) {
        let mut game = game();
        at(&mut game, now.0, now.1, Step::Cleanup);
        assert_eq!(ends_with_turn(&game, &duration, 3, ME), ends);
    }

    #[rstest]
    #[case::the_end_of_it(Duration::UntilEndOfYourNextTurn)]
    #[case::its_beginning(Duration::UntilYourNextTurn)]
    #[case::its_upkeep(Duration::UntilYourNextUpkeep)]
    fn an_effect_waiting_for_the_next_turn_of_a_player_who_left_lasts_until_it_would_have_begun(
        #[case] duration: Duration,
    ) {
        let mut game = game();
        let effect = effect(&game, duration, FOE);
        at(&mut game, 3, ME, Step::Main1);
        assert!(effect.is_active(&game));
        let lost = Event::PlayerLost {
            player: FOE,
            reason: LossReason::Conceded,
        };
        apply_event(&mut game, &lost).unwrap();
        assert!(effect.is_active(&game));
        let next = Event::TurnBegan {
            number: 4,
            active: ME,
            extra: false,
        };
        apply_event(&mut game, &next).unwrap();
        assert!(!effect.is_active(&game));
    }

    #[rstest]
    #[case::control_to_a_player_who_left(Modification::SetController(FOE), false)]
    #[case::control_to_a_player_in_the_game(Modification::SetController(ME), true)]
    #[case::another_change_stays(Modification::SwitchPowerToughness, true)]
    fn an_effect_that_gives_control_to_a_player_who_left_ends(
        #[case] modification: Modification,
        #[case] active: bool,
    ) {
        let mut game = game();
        let mut effect = effect(&game, Duration::Forever, ME);
        effect.modification = modification;
        let lost = Event::PlayerLost {
            player: FOE,
            reason: LossReason::Conceded,
        };
        apply_event(&mut game, &lost).unwrap();
        assert_eq!(effect.is_active(&game), active);
    }

    #[rstest]
    #[case::stays_away(false)]
    #[case::returns_as_a_new_object(true)]
    fn an_effect_that_follows_its_source_ends_when_the_source_leaves(#[case] returns: bool) {
        let mut game = game();
        let effect = effect(&game, Duration::WhileSourceOnBattlefield, ME);
        let source = named(&game, "Source");
        leaves(&mut game, source);
        assert!(!effect.is_active(&game));
        if returns {
            let back = Event::ZoneChanged {
                object: source.id,
                from: Zone::Graveyard(ME),
                to: Zone::Battlefield,
                cause: ZoneCause::Moved,
            };
            apply_event(&mut game, &back).unwrap();
            assert_eq!(game.object(source.id).unwrap().zone(), Zone::Battlefield);
            assert!(
                !effect.is_active(&game),
                "the permanent that came back is a new object (CR 400.7)"
            );
        }
    }

    fn counters(game: &mut GameState, on: &str, counter: &str, delta: i32) {
        let on = crate::choose::Target::Object(named(game, on));
        let counter = match counter {
            "charge" => CounterKind::Charge,
            other => CounterKind::Other(other.into()),
        };
        let event = Event::CountersChanged(crate::counters::CountersChanged { on, counter, delta });
        apply_event(game, &event).unwrap();
    }

    #[rstest]
    #[case::no_counter_yet(&[], false)]
    #[case::the_counter_is_there(&[("Wolf", "vow", 1)], true)]
    #[case::a_second_counter_changes_nothing(&[("Wolf", "vow", 2)], true)]
    #[case::the_counter_is_off(&[("Wolf", "vow", 1), ("Wolf", "vow", -1)], false)]
    #[case::one_of_two_counters_off(&[("Wolf", "vow", 2), ("Wolf", "vow", -1)], true)]
    #[case::the_counter_is_on_another_creature(&[("Bear", "vow", 1)], false)]
    #[case::a_counter_of_another_kind(&[("Wolf", "charge", 1)], false)]
    fn an_effect_that_follows_a_counter_lasts_while_every_object_it_names_holds_one(
        #[case] changes: &[(&str, &str, i32)],
        #[case] active: bool,
    ) {
        let mut game = game();
        let effect = effect(
            &game,
            Duration::WhileHasCounter(Box::new(CounterKind::Other("vow".into()))),
            ME,
        );
        for (on, counter, delta) in changes {
            counters(&mut game, on, counter, *delta);
        }
        assert_eq!(effect.is_active(&game), active);
        assert_eq!(effect.is_active_before_control(&game), active);
    }

    #[test]
    fn an_effect_that_follows_a_counter_ends_with_the_object_and_for_good() {
        let vow = CounterKind::Other("vow".into());
        let mut game = game();
        let effect = effect(&game, Duration::WhileHasCounter(Box::new(vow.clone())), ME);
        counters(&mut game, "Wolf", "vow", 1);
        assert!(effect.is_active(&game));
        let wolf = named(&game, "Wolf");
        leaves(&mut game, wolf);
        assert!(!effect.is_active(&game), "it left the battlefield");
        let back = Event::ZoneChanged {
            object: wolf.id,
            from: Zone::Graveyard(ME),
            to: Zone::Battlefield,
            cause: ZoneCause::Moved,
        };
        apply_event(&mut game, &back).unwrap();
        counters(&mut game, "Wolf", "vow", 1);
        assert!(
            !effect.is_active(&game),
            "the permanent that came back with a counter is a new object (CR 400.7)"
        );
    }

    #[rstest]
    #[case::all_creatures(Selector::AllCreatures)]
    #[case::the_creatures_of_a_player(Selector::CreaturesControlledBy(ME))]
    fn a_group_effect_never_follows_a_counter(#[case] selector: Selector) {
        let vow = CounterKind::Other("vow".into());
        let mut game = game();
        counters(&mut game, "Wolf", "vow", 1);
        let mut effect = effect(&game, Duration::WhileHasCounter(Box::new(vow)), ME);
        effect.selector = selector;
        assert!(!effect.is_active(&game));
    }

    #[test]
    fn an_effect_without_a_source_does_not_follow_one() {
        let game = game();
        let mut effect = effect(&game, Duration::WhileSourceOnBattlefield, ME);
        effect.source = None;
        assert!(!effect.is_active(&game));
    }

    #[rstest]
    #[case::the_object_is_still_there(&[false], true)]
    #[case::it_changed_zones(&[true], false)]
    #[case::one_of_two_is_still_there(&[true, false], true)]
    #[case::both_changed_zones(&[true, true], false)]
    fn an_effect_is_spent_when_no_object_it_named_is_the_object_it_named(
        #[case] moved: &[bool],
        #[case] active: bool,
    ) {
        let mut game = game();
        let named_by_it = [named(&game, "Wolf"), named(&game, "Bear")];
        let effect = ContinuousEffect::new(
            EffectId(0),
            Selector::Objects(named_by_it[..moved.len()].to_vec()),
            Modification::ModifyPowerToughness {
                power: 1,
                toughness: 1,
            },
            Duration::Forever,
            0,
        );
        for (object, gone) in named_by_it.iter().zip(moved) {
            if *gone {
                leaves(&mut game, *object);
            }
        }
        assert_eq!(effect.is_active(&game), active);
    }

    #[test]
    fn a_selector_names_the_incarnation_it_was_given() {
        let mut game = game();
        let wolf = named(&game, "Wolf");
        let selector = Selector::objects(&game, [wolf.id, ObjectId(u64::MAX)]);
        assert_eq!(selector, Selector::Objects(vec![wolf]));
        let chars = crate::characteristics(&game, wolf.id).unwrap();
        assert!(selector.matches(game.object(wolf.id).unwrap(), &chars, ME));
        game.objects.get_mut(&wolf.id).unwrap().counter += 1;
        assert!(!selector.matches(game.object(wolf.id).unwrap(), &chars, ME));
    }

    #[test]
    fn folding_an_effect_advances_the_counters_and_expiring_it_removes_it() {
        let mut game = game();
        let mut later = effect(&game, Duration::UntilEndOfTurn, ME);
        later.id = EffectId(6);
        later.timestamp = 20;
        apply_event(
            &mut game,
            &Event::EffectCreated {
                effect: later.into(),
            },
        )
        .unwrap();
        assert_eq!((game.next_effect, game.next_timestamp), (7, 21));
        let earlier = effect(&game, Duration::UntilEndOfTurn, ME);
        apply_event(
            &mut game,
            &Event::EffectCreated {
                effect: earlier.into(),
            },
        )
        .unwrap();
        assert_eq!(
            (game.next_effect, game.next_timestamp),
            (7, 21),
            "an older effect does not move the counters back"
        );
        assert_eq!(game.effects().len(), 2);
        apply_event(&mut game, &Event::EffectExpired { id: EffectId(6) }).unwrap();
        assert_eq!(game.effects().len(), 1);
        assert!(apply_event(&mut game, &Event::EffectExpired { id: EffectId(6) }).is_err());
    }

    #[test]
    fn an_effect_that_cannot_follow_from_the_state_is_refused() {
        let mut game = game();
        let made = effect(&game, Duration::UntilEndOfTurn, ME);
        apply_event(
            &mut game,
            &Event::EffectCreated {
                effect: made.clone().into(),
            },
        )
        .unwrap();
        let hash = game.state_hash();
        let mut wrong_layer = made.clone();
        wrong_layer.id = EffectId(1);
        wrong_layer.layer = Some(Layer::Type);
        let mut same_id = made.clone();
        same_id.timestamp = 5;
        let mut no_source = effect(&game, Duration::WhileSourceOnBattlefield, ME);
        no_source.id = EffectId(2);
        no_source.source = None;
        for refused in [wrong_layer, same_id, no_source] {
            assert!(
                apply_event(
                    &mut game,
                    &Event::EffectCreated {
                        effect: refused.into()
                    }
                )
                .is_err()
            );
        }
        assert_eq!(game.state_hash(), hash, "a refused event changes nothing");
    }
}
