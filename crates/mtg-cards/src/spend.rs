//! What mana added with a restriction may be spent on ("Spend this mana only to cast creature spells"), and what happens
//! when mana is spent on a kind of spell ("When that mana is spent to cast a creature spell, scry 1").

use mtg_core::card::{CardType, CardTypes, Subtype, Supertype};
use mtg_core::color::{Color, ColorSet};
use mtg_core::ids::ObjectId;
use serde::{Deserialize, Serialize};

use crate::effect::Effect;

/// A kind of spell, or of the source of an ability: every part that is listed must hold.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct SpendFilter {
    /// Has at least one of these card types; none listed means any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<CardType>>", optional))]
    pub types: Vec<CardType>,
    /// Has none of these card types ("noncreature").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<CardType>>", optional))]
    pub without: Vec<CardType>,
    /// Has at least one of these supertypes; none listed means any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Supertype>>", optional))]
    pub supertypes: Vec<Supertype>,
    /// Has at least one of these subtypes; none listed means any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Subtype>>", optional))]
    pub subtypes: Vec<Subtype>,
    /// Has at least one of these colors ("a red spell"); none listed means any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Color>>", optional))]
    pub colors: Vec<Color>,
    /// Has two or more colors.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub multicolored: bool,
    /// Has the creature type chosen as the source entered the battlefield; the engine puts that type in `subtypes` when the mana is added.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub chosen_type: bool,
    /// Its mana value is at least this ("spells with mana value 5 or greater"); 0 means any.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub min_value: u32,
    /// Facts about the spell beyond its kind that must all hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<SpendFact>>", optional))]
    pub facts: Vec<SpendFact>,
    /// Has none of these subtypes ("a non-Human creature spell").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Subtype>>", optional))]
    pub not_subtypes: Vec<Subtype>,
    /// Has the color chosen as the source entered the battlefield ("spells of that color"); the engine puts that color
    /// in `colors` when the mana is added.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub chosen_color: bool,
}

/// A fact about a spell that a restriction reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SpendFact {
    /// It has {X} in its mana cost ("spells with {X} in their mana costs").
    XInCost,
    /// The caster does not own it ("spells you don't own").
    NotOwned,
    /// It is cast from a graveyard ("a spell from your graveyard").
    FromGraveyard,
    /// It is cast from its caster's own graveyard ("a spell from your graveyard"); a card always goes to its owner's graveyard.
    FromYourGraveyard,
    /// It shares a creature type with a commander of the caster ("a creature spell that shares a creature type with your commander").
    SharesCommanderType,
    /// The source of the ability is on the battlefield ("abilities of artifacts on the battlefield").
    OnBattlefield,
    /// It has no color ("colorless spells").
    Colorless,
    /// It is cast from exile ("spells from exile").
    FromExile,
    /// It is cast from anywhere other than its caster's hand ("a spell from anywhere other than your hand").
    NotFromHand,
    /// It has devoid ("a spell with devoid").
    Devoid,
    /// It has flashback ("spells with flashback").
    Flashback,
    /// It has foretell ("spells that have foretell").
    Foretell,
    /// It is a commander its caster owns ("your commander").
    YourCommander,
    /// It is cast face down ("face-down spells", CR 708.4).
    FaceDown,
    /// Its kicker was paid as it was cast ("kicked spells", CR 702.33d).
    Kicked,
    /// It has freerunning ("a spell that has freerunning", CR 702.173).
    Freerunning,
    /// It has no abilities ("creature spells with no abilities", CR 113.1).
    NoAbilities,
    /// It has one or more colors ("a spell that's one or more colors").
    Colored,
    /// It has no {X} in its mana cost ("without {X} in its mana cost").
    NoXInCost,
    /// It has exactly one color ("monocolored spells", CR 105.2a).
    Monocolored,
    /// The ability activated is an equip ability ("activate an equip ability", CR 702.6).
    Equip,
    /// It is cast for its disturb cost ("pay a disturb cost", CR 702.146).
    Disturb,
    /// The ability activated is a power-up ability ("activate power-up abilities", `Limit::PowerUp`).
    R6103PowerUp,
    /// It has exactly three colors ("spells with exactly three colors", CR 105.2).
    R6103ThreeColors,
}

/// A special action (CR 116.2) whose cost restricted mana may pay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SpecialAction {
    /// Turning a face-down permanent face up (CR 116.2b).
    TurnFaceUp,
    /// Turning a permanent face up for its morph or megamorph cost, or a manifested creature for its mana cost: no disguise
    /// cost and no cloaked creature ("pay a mana cost to turn a manifested creature face up, or pay a morph cost").
    TurnUpMorphOrManifest,
    /// Unlocking a door of a Room (CR 709.5).
    Unlock,
    /// Foretelling a card from a hand (CR 702.143a).
    Foretell,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(flag: &bool) -> bool {
    !*flag
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn no_colors(colors: &ColorSet) -> bool {
    colors.is_empty()
}

#[allow(clippy::trivially_copy_pass_by_ref)]
/// Whether a count is zero, for `skip_serializing_if`.
pub(crate) const fn is_zero(number: &u32) -> bool {
    *number == 0
}

/// The mana one source supplied to a payment: what the source was as it paid, and how many of its mana were spent.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpentFrom {
    /// The source as it paid.
    pub traits: SpendTraits,
    /// How many of its mana were spent.
    pub count: u32,
    /// The type of each of its mana spent, in the order spent ("{S} of any of that spell's colors", CR 106.3); empty
    /// when not kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<mtg_core::mana::ManaType>>", optional)
    )]
    pub r113_mana: Vec<mtg_core::mana::ManaType>,
}

/// What a spell or an ability source is, as far as a restriction reads it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
// Each flag is a separate fact a filter reads, and each is left out of the wire form while false.
#[allow(clippy::struct_excessive_bools)]
pub struct SpendTraits {
    /// Its card types.
    pub types: CardTypes,
    /// The permanent that made the mana and how many times it had changed zones, for a mana source ("mana produced by
    /// ~"); none for a spell or the source of an ability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub made_by: Option<(ObjectId, u32)>,
    /// The card cast and how many times it had changed zones, as it was in the zone it is cast from, for a spell cast
    /// from exile (`SpendOn::R114LastExiled`); none otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub r114_card: Option<(ObjectId, u32)>,
    /// Its supertypes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Supertype>>", optional))]
    pub supertypes: Vec<Supertype>,
    /// Its subtypes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Subtype>>", optional))]
    pub subtypes: Vec<Subtype>,
    /// It is every creature type (changeling, CR 702.73a).
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub all_creature_types: bool,
    /// How many colors it has.
    pub colors: u8,
    /// Which colors it has.
    #[serde(default, skip_serializing_if = "no_colors")]
    #[cfg_attr(feature = "ts", ts(as = "Option<ColorSet>", optional))]
    pub color_set: ColorSet,
    /// Its mana value.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub value: u32,
    /// It has {X} in its mana cost.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub x_in_cost: bool,
    /// The caster does not own it.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub not_owned: bool,
    /// It is cast from a graveyard.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub from_graveyard: bool,
    /// It shares a creature type with a commander of the caster.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub shares_commander_type: bool,
    /// The source of the ability is on the battlefield.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub on_battlefield: bool,
    /// It is cast from exile.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub from_exile: bool,
    /// It is cast from a zone other than its caster's hand.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub not_from_hand: bool,
    /// It has devoid.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub devoid: bool,
    /// It has flashback.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub flashback: bool,
    /// It has foretell.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub foretell: bool,
    /// It is a commander its caster owns.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub your_commander: bool,
    /// It is cast face down.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub face_down: bool,
    /// Its kicker is paid.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub kicked: bool,
    /// It has freerunning.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub freerunning: bool,
    /// It has no abilities.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub no_abilities: bool,
    /// The ability activated is an equip ability.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub equip: bool,
    /// It is cast for its disturb cost.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub disturb: bool,
    /// The ability activated is a power-up ability.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub power_up: bool,
}

impl SpendFilter {
    /// A filter of one card type ("creature spells").
    pub fn of_type(card_type: CardType) -> Self {
        SpendFilter {
            types: vec![card_type],
            ..SpendFilter::default()
        }
    }

    /// The filter with the chosen creature type put in its subtypes; `None` when it asks for one and none was chosen.
    pub fn resolved(&self, chosen: Option<&Subtype>) -> Option<SpendFilter> {
        if !self.chosen_type {
            return Some(self.clone());
        }
        Some(SpendFilter {
            subtypes: vec![chosen?.clone()],
            chosen_type: false,
            ..self.clone()
        })
    }

    /// The filter with the chosen color put in its colors; `None` when it asks for one and none was chosen.
    pub fn with_color(&self, chosen: Option<Color>) -> Option<SpendFilter> {
        if !self.chosen_color {
            return Some(self.clone());
        }
        Some(SpendFilter {
            colors: vec![chosen?],
            chosen_color: false,
            ..self.clone()
        })
    }

    /// Whether something with these traits is of the kind; a filter whose chosen type or color is not resolved holds
    /// for nothing.
    pub fn holds(&self, traits: &SpendTraits) -> bool {
        let any = |wanted: &[CardType]| wanted.iter().any(|t| traits.types.contains(*t));
        let has = |subtype: &Subtype| {
            traits.subtypes.contains(subtype)
                || (traits.all_creature_types && subtype.is_creature_type())
        };
        !self.chosen_type
            && !self.chosen_color
            && !self.not_subtypes.iter().any(has)
            && (self.types.is_empty() || any(&self.types))
            && !any(&self.without)
            && (self.supertypes.is_empty()
                || self
                    .supertypes
                    .iter()
                    .any(|s| traits.supertypes.contains(s)))
            && (self.subtypes.is_empty() || self.subtypes.iter().any(has))
            && (self.colors.is_empty() || self.colors.iter().any(|c| traits.color_set.contains(*c)))
            && (!self.multicolored || traits.colors >= 2)
            && traits.value >= self.min_value
            && self.facts.iter().all(|fact| match fact {
                SpendFact::XInCost => traits.x_in_cost,
                SpendFact::NotOwned => traits.not_owned,
                SpendFact::FromGraveyard => traits.from_graveyard,
                SpendFact::FromYourGraveyard => traits.from_graveyard && !traits.not_owned,
                SpendFact::SharesCommanderType => traits.shares_commander_type,
                SpendFact::OnBattlefield => traits.on_battlefield,
                SpendFact::Colorless => traits.colors == 0,
                SpendFact::FromExile => traits.from_exile,
                SpendFact::NotFromHand => traits.not_from_hand,
                SpendFact::Devoid => traits.devoid,
                SpendFact::Flashback => traits.flashback,
                SpendFact::Foretell => traits.foretell,
                SpendFact::YourCommander => traits.your_commander,
                SpendFact::FaceDown => traits.face_down,
                SpendFact::Kicked => traits.kicked,
                SpendFact::Freerunning => traits.freerunning,
                SpendFact::NoAbilities => traits.no_abilities,
                SpendFact::Colored => traits.colors >= 1,
                SpendFact::NoXInCost => !traits.x_in_cost,
                SpendFact::Monocolored => traits.colors == 1,
                SpendFact::Equip => traits.equip,
                SpendFact::Disturb => traits.disturb,
                SpendFact::R6103PowerUp => traits.power_up,
                SpendFact::R6103ThreeColors => traits.colors == 3,
            })
    }
}

/// How long mana stays in a pool: it is lost as the step ends unless the effect that added it says otherwise.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ManaLasts {
    /// Lost as the step ends (CR 500.4).
    #[default]
    Step,
    /// Kept as steps end and lost as the combat phase ends ("Until end of combat, you don't lose this mana as steps end").
    Combat,
    /// Kept as steps and phases end and lost as the turn ends ("Until end of turn, you don't lose this mana as steps and phases end").
    Turn,
}

impl ManaLasts {
    /// Whether it is the default, which the card files and the wire forms leave out.
    pub const fn is_step(&self) -> bool {
        matches!(self, ManaLasts::Step)
    }
}

/// One thing mana may be spent on; a restriction lists the uses that are allowed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub enum SpendOn {
    /// Casting a spell of the kind.
    Spell(SpendFilter),
    /// Activating an ability whose source is of the kind; a mana ability is not paid for, so none counts.
    Ability(SpendFilter),
    /// Paying a cost that is neither a spell's nor an ability's ("unless its controller pays {2}", a ward cost).
    OtherCosts,
    /// Paying a cost that has {X} in it, of a spell or of an ability.
    CostWithX,
    /// Paying any cost that has {C} in it, of a spell, of an ability or one an effect asks for.
    CostWithColorless,
    /// Paying a cumulative upkeep cost (CR 702.24a): "Spend this mana only to pay cumulative upkeep costs".
    CumulativeUpkeep,
    /// Not a restriction: the mana may be spent on anything, and spending it on a spell of the kind sets off the effects
    /// ("When that mana is spent to cast a creature spell, scry 1").
    When(Box<WhenSpent>),
    /// Not a restriction: a spell of the kind that this mana helps pay for can't be countered ("Spend this mana only to
    /// cast a creature spell, and that spell can't be countered").
    Uncounterable(SpendFilter),
    /// Not a restriction: the mana came from a snow source, so it pays for `{S}` (CR 107.4h) and counts as snow mana spent.
    Snow,
    /// Not a restriction: a spell of the kind that this mana is spent on enters with more counters or gains a keyword
    /// ("If that mana is spent on a creature spell, it gains haste until end of turn").
    Enters(Box<EntersBonus>),
    /// Paying for a special action of the kind ("to turn permanents face up", "unlock a door").
    Special(SpecialAction),
    /// Not a restriction of what is paid for: the mana pays no generic mana cost ("This mana can't be spent to pay generic
    /// mana costs", CR 106.6), only colored symbols and the colored half of a hybrid or Phyrexian one.
    R112NotGeneric,
    /// Casting the card the source of the mana exiled last, while it stays exiled ("Spend this mana only to cast the last
    /// card exiled with this artifact", CR 607.2a): the engine fixes that card as the mana is added, so a card exiled
    /// later does not change what the mana pays for; mana added while the source holds no exiled card pays for nothing.
    R114LastExiled {
        /// The card as it is in exile, filled in as the mana is added; a card file leaves it out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        card: Option<(ObjectId, u32)>,
    },
}

/// What a permanent spell gets when mana with the rider is spent to cast it: additional +1/+1 counters as it enters
/// (CR 614.1c) and a keyword once it is on the battlefield.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct EntersBonus {
    /// The spells the mana must pay for.
    pub spell: SpendFilter,
    /// The additional +1/+1 counters it enters with, for each such mana spent.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub counters: u32,
    /// The permanent enters with as many more +1/+1 counters as times it has been cast from the command zone this game,
    /// this cast included ("it enters with a number of additional +1/+1 counters on it equal to the number of times it's
    /// been cast from the command zone this game").
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub per_command_cast: bool,
    /// The keyword the permanent gains.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "unknown", optional))]
    pub keyword: Option<crate::keyword::Keyword>,
    /// The keyword lasts until end of turn; left out means for as long as the permanent stays.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub this_turn: bool,
    /// The keyword lasts until the next turn of the player who spent the mana.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub until_your_next_turn: bool,
}

/// What happens when a mana is spent to cast a spell of some kind: a triggered ability of the permanent that added the
/// mana, controlled by the player who spends it, that triggers as the spell is cast. The ability can read the spell as
/// the name `spell` and as the triggering object.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct WhenSpent {
    /// The spells whose casting the mana must pay for to set it off.
    pub spell: SpendFilter,
    /// Paying for an activated ability sets it off too ("to cast a spell or activate an ability"); `Triggering` is then
    /// that ability.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub abilities: bool,
    /// What the ability does.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub effects: Vec<Effect>,
    /// The permanent that added the mana, filled in as the mana is added; a card file leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub source: Option<ObjectId>,
}

impl WhenSpent {
    /// The rider as the entry of `only` for mana added by `source`; `None` when its spells ask for a creature type and
    /// none was chosen, so the mana sets nothing off.
    pub fn entry(&self, chosen: Option<&Subtype>, source: Option<ObjectId>) -> Option<SpendOn> {
        Some(SpendOn::When(Box::new(WhenSpent {
            spell: self.spell.resolved(chosen)?,
            abilities: self.abilities,
            effects: self.effects.clone(),
            source,
        })))
    }
}

impl SpendOn {
    /// Whether the use limits what the mana may be spent on; a rider does not.
    pub const fn restricts(&self) -> bool {
        !matches!(
            self,
            SpendOn::When(_)
                | SpendOn::Uncounterable(_)
                | SpendOn::Snow
                | SpendOn::Enters(_)
                | SpendOn::R112NotGeneric
        )
    }

    /// The riders among `only` that change the permanent a spell becomes.
    pub fn enters_bonuses(only: &[SpendOn]) -> impl Iterator<Item = &EntersBonus> {
        only.iter().filter_map(|on| match on {
            SpendOn::Enters(bonus) => Some(&**bonus),
            _ => None,
        })
    }

    /// The riders among `only`: what spending the mana on a spell sets off.
    pub fn riders(only: &[SpendOn]) -> impl Iterator<Item = &WhenSpent> {
        only.iter().filter_map(|on| match on {
            SpendOn::When(rider) => Some(&**rider),
            _ => None,
        })
    }

    /// The filters of the uses that keep a spell from being countered.
    pub fn uncounterable(only: &[SpendOn]) -> impl Iterator<Item = &SpendFilter> {
        only.iter().filter_map(|on| match on {
            SpendOn::Uncounterable(filter) => Some(filter),
            _ => None,
        })
    }

    /// The use with the chosen creature type put in its filter; `None` when it asks for a type and none was chosen.
    pub fn resolved(&self, chosen: Option<&Subtype>) -> Option<SpendOn> {
        Some(match self {
            SpendOn::Spell(filter) => SpendOn::Spell(filter.resolved(chosen)?),
            SpendOn::Ability(filter) => SpendOn::Ability(filter.resolved(chosen)?),
            SpendOn::CostWithX => SpendOn::CostWithX,
            SpendOn::OtherCosts => SpendOn::OtherCosts,
            SpendOn::CostWithColorless => SpendOn::CostWithColorless,
            SpendOn::CumulativeUpkeep => SpendOn::CumulativeUpkeep,
            SpendOn::When(rider) => rider.entry(chosen, rider.source)?,
            SpendOn::Uncounterable(filter) => SpendOn::Uncounterable(filter.resolved(chosen)?),
            SpendOn::Snow => SpendOn::Snow,
            SpendOn::R112NotGeneric => SpendOn::R112NotGeneric,
            SpendOn::R114LastExiled { card } => SpendOn::R114LastExiled { card: *card },
            SpendOn::Special(action) => SpendOn::Special(*action),
            SpendOn::Enters(bonus) => SpendOn::Enters(Box::new(EntersBonus {
                spell: bonus.spell.resolved(chosen)?,
                ..(**bonus).clone()
            })),
        })
    }

    /// "Cast creature spells."
    pub fn spells(filter: SpendFilter) -> Self {
        SpendOn::Spell(filter)
    }

    /// "Activate abilities."
    pub fn abilities() -> Self {
        SpendOn::Ability(SpendFilter::default())
    }
}

/// The uses with the chosen color put in their filters; the uses that ask for a color when none was chosen are dropped,
/// and `None` when that leaves a restriction no use satisfies.
pub fn resolve_color(only: &[SpendOn], chosen: Option<Color>) -> Option<Vec<SpendOn>> {
    let kept: Vec<SpendOn> = only
        .iter()
        .filter_map(|on| match on {
            SpendOn::Spell(filter) => filter.with_color(chosen).map(SpendOn::Spell),
            SpendOn::Ability(filter) => filter.with_color(chosen).map(SpendOn::Ability),
            other => Some(other.clone()),
        })
        .collect();
    let restricted = only.iter().any(SpendOn::restricts);
    (!restricted || kept.iter().any(SpendOn::restricts)).then_some(kept)
}

/// The uses with the chosen creature type put in them; the uses that ask for a type when none was chosen are dropped,
/// and `None` when that leaves a restriction no use satisfies.
pub fn resolve_uses(only: &[SpendOn], chosen: Option<&Subtype>) -> Option<Vec<SpendOn>> {
    let kept: Vec<SpendOn> = only.iter().filter_map(|on| on.resolved(chosen)).collect();
    let restricted = only.iter().any(SpendOn::restricts);
    (!restricted || kept.iter().any(SpendOn::restricts)).then_some(kept)
}

#[cfg(test)]
mod tests {
    //! Goal: a spend filter holds for exactly the things whose traits satisfy every part it lists, and a use serializes as the card files write it.
    use rstest::rstest;

    use super::*;

    fn traits(
        types: &[CardType],
        supertypes: &[Supertype],
        subtypes: &[&str],
        colors: u8,
    ) -> SpendTraits {
        SpendTraits {
            types: types.iter().copied().collect(),
            supertypes: supertypes.to_vec(),
            subtypes: subtypes.iter().map(|s| Subtype((*s).to_owned())).collect(),
            colors,
            ..SpendTraits::default()
        }
    }

    #[rstest]
    #[case::any(r"{}", &[CardType::Land], &[], &[], 0, true)]
    #[case::type_held(r#"{"types":["Creature"]}"#, &[CardType::Creature], &[], &[], 1, true)]
    #[case::type_missing(r#"{"types":["Creature"]}"#, &[CardType::Artifact], &[], &[], 0, false)]
    #[case::one_of_two_types(r#"{"types":["Instant","Sorcery"]}"#, &[CardType::Sorcery], &[], &[], 1, true)]
    #[case::artifact_creature_is_both(r#"{"types":["Artifact"]}"#, &[CardType::Artifact, CardType::Creature], &[], &[], 0, true)]
    #[case::noncreature(r#"{"without":["Creature"]}"#, &[CardType::Instant], &[], &[], 1, true)]
    #[case::noncreature_refuses_a_creature(r#"{"without":["Creature"]}"#, &[CardType::Artifact, CardType::Creature], &[], &[], 0, false)]
    #[case::legendary(r#"{"supertypes":["Legendary"]}"#, &[CardType::Creature], &[Supertype::Legendary], &[], 1, true)]
    #[case::subtype(r#"{"types":["Creature"],"subtypes":["Dragon"]}"#, &[CardType::Creature], &[], &["Dragon"], 1, true)]
    #[case::wrong_subtype(r#"{"types":["Creature"],"subtypes":["Dragon"]}"#, &[CardType::Creature], &[], &["Elf"], 1, false)]
    #[case::multicolored(r#"{"multicolored":true}"#, &[CardType::Creature], &[], &[], 2, true)]
    #[case::one_color_is_not_multicolored(r#"{"multicolored":true}"#, &[CardType::Creature], &[], &[], 1, false)]
    fn a_filter_holds_when_every_listed_part_does(
        #[case] json: &str,
        #[case] types: &[CardType],
        #[case] supertypes: &[Supertype],
        #[case] subtypes: &[&str],
        #[case] colors: u8,
        #[case] holds: bool,
    ) {
        let filter: SpendFilter = serde_json::from_str(json).unwrap();
        assert_eq!(
            filter.holds(&traits(types, supertypes, subtypes, colors)),
            holds
        );
    }

    #[rstest]
    #[case::value_met(r#"{"min_value":5}"#, 5, false, false, false, true)]
    #[case::value_above(r#"{"min_value":5}"#, 7, false, false, false, true)]
    #[case::value_short(r#"{"min_value":5}"#, 4, false, false, false, false)]
    #[case::x_in_the_cost(r#"{"facts":["XInCost"]}"#, 0, true, false, false, true)]
    #[case::no_x_in_the_cost(r#"{"facts":["XInCost"]}"#, 9, false, false, false, false)]
    #[case::not_owned(r#"{"facts":["NotOwned"]}"#, 0, false, true, false, true)]
    #[case::owned(r#"{"facts":["NotOwned"]}"#, 0, false, false, false, false)]
    #[case::from_a_graveyard(r#"{"facts":["FromGraveyard"]}"#, 0, false, false, true, true)]
    #[case::from_a_hand(r#"{"facts":["FromGraveyard"]}"#, 0, false, false, false, false)]
    #[case::from_your_graveyard(r#"{"facts":["FromYourGraveyard"]}"#, 0, false, false, true, true)]
    #[case::from_an_opponents_graveyard(
        r#"{"facts":["FromYourGraveyard"]}"#,
        0,
        false,
        true,
        true,
        false
    )]
    #[case::from_a_hand_not_a_graveyard(
        r#"{"facts":["FromYourGraveyard"]}"#,
        0,
        false,
        false,
        false,
        false
    )]
    #[case::every_part(
        r#"{"min_value":3,"facts":["NotOwned","FromGraveyard"]}"#,
        3,
        false,
        true,
        false,
        false
    )]
    fn a_filter_reads_the_value_the_cost_the_owner_and_the_zone(
        #[case] json: &str,
        #[case] value: u32,
        #[case] x_in_cost: bool,
        #[case] not_owned: bool,
        #[case] from_graveyard: bool,
        #[case] holds: bool,
    ) {
        let filter: SpendFilter = serde_json::from_str(json).unwrap();
        let spell = SpendTraits {
            value,
            x_in_cost,
            not_owned,
            from_graveyard,
            ..SpendTraits::default()
        };
        assert_eq!(filter.holds(&spell), holds);
        assert_eq!(
            serde_json::from_str::<SpendFilter>(&serde_json::to_string(&filter).unwrap()).unwrap(),
            filter
        );
    }

    fn elf() -> Subtype {
        Subtype("Elf".to_owned())
    }

    fn chosen_creature() -> SpendFilter {
        SpendFilter {
            types: vec![CardType::Creature],
            chosen_type: true,
            ..SpendFilter::default()
        }
    }

    #[rstest]
    #[case::the_type_chosen(Some(elf()), &["Elf"], true)]
    #[case::another_type(Some(elf()), &["Goblin"], false)]
    #[case::no_type_chosen(None, &["Elf"], false)]
    fn a_filter_of_the_chosen_type_holds_for_that_type_once_resolved(
        #[case] chosen: Option<Subtype>,
        #[case] subtypes: &[&str],
        #[case] holds: bool,
    ) {
        let filter = chosen_creature();
        let creature = traits(&[CardType::Creature], &[], subtypes, 1);
        assert!(!filter.holds(&creature), "unresolved, it holds for nothing");
        let resolved = filter.resolved(chosen.as_ref());
        assert_eq!(
            resolved.is_some_and(|resolved| resolved.holds(&creature)),
            holds
        );
    }

    #[test]
    fn uses_without_a_chosen_type_are_dropped_and_a_restriction_left_empty_is_refused() {
        let uses = [SpendOn::Spell(chosen_creature()), SpendOn::abilities()];
        assert_eq!(resolve_uses(&uses, None), Some(vec![SpendOn::abilities()]));
        assert_eq!(resolve_uses(&uses[..1], None), None);
        let chosen = elf();
        let kept = resolve_uses(&uses[..1], Some(&chosen)).unwrap();
        assert_eq!(kept.len(), 1);
        assert!(matches!(&kept[0], SpendOn::Spell(f) if f.subtypes == [elf()] && !f.chosen_type));
        assert_eq!(resolve_uses(&[], None), Some(Vec::new()));
    }

    #[rstest]
    #[case::spells(
        SpendOn::spells(SpendFilter::of_type(CardType::Creature)),
        r#"{"Spell":{"types":["Creature"]}}"#
    )]
    #[case::abilities(SpendOn::abilities(), r#"{"Ability":{}}"#)]
    #[case::x(SpendOn::CostWithX, r#""CostWithX""#)]
    #[case::a_rider(
        SpendOn::When(Box::new(scry_rider(SpendFilter {
            types: vec![CardType::Creature],
            facts: vec![SpendFact::SharesCommanderType],
            ..SpendFilter::default()
        }))),
        r#"{"When":{"spell":{"types":["Creature"],"facts":["SharesCommanderType"]},"effects":[{"Scry":{}}]}}"#
    )]
    fn a_use_is_written_without_its_empty_parts(#[case] on: SpendOn, #[case] json: &str) {
        assert_eq!(serde_json::to_string(&on).unwrap(), json);
        assert_eq!(serde_json::from_str::<SpendOn>(json).unwrap(), on);
    }

    /// "When that mana is spent to cast <spell>, scry 1."
    fn scry_rider(spell: SpendFilter) -> WhenSpent {
        WhenSpent {
            abilities: false,
            spell,
            effects: vec![Effect::Scry {
                who: crate::refs::Ref::You,
                count: crate::value::Amount::one(),
            }],
            source: None,
        }
    }

    #[rstest]
    #[case::a_color_held(r#"{"colors":["Red"]}"#, &[Color::Red], true)]
    #[case::one_of_two_colors(r#"{"colors":["Red","Blue"]}"#, &[Color::Blue, Color::Green], true)]
    #[case::another_color(r#"{"colors":["Red"]}"#, &[Color::Green], false)]
    #[case::colorless(r#"{"colors":["Red"]}"#, &[], false)]
    #[case::any_color_when_none_listed(r"{}", &[], true)]
    fn a_filter_of_colors_holds_for_a_spell_of_one_of_them(
        #[case] json: &str,
        #[case] colors: &[Color],
        #[case] holds: bool,
    ) {
        let filter: SpendFilter = serde_json::from_str(json).unwrap();
        let spell = SpendTraits {
            color_set: colors.iter().fold(ColorSet::EMPTY, |set, c| set.with(*c)),
            ..SpendTraits::default()
        };
        assert_eq!(filter.holds(&spell), holds);
    }

    #[rstest]
    #[case::sharing(true, true)]
    #[case::not_sharing(false, false)]
    fn the_commander_fact_reads_what_the_engine_worked_out(
        #[case] shares: bool,
        #[case] holds: bool,
    ) {
        let filter: SpendFilter =
            serde_json::from_str(r#"{"types":["Creature"],"facts":["SharesCommanderType"]}"#)
                .unwrap();
        let mut spell = traits(&[CardType::Creature], &[], &[], 1);
        spell.shares_commander_type = shares;
        assert_eq!(filter.holds(&spell), holds);
        spell.types = CardTypes::default();
        assert!(!filter.holds(&spell), "a creature spell only");
    }

    #[test]
    fn a_rider_restricts_nothing_and_a_restriction_beside_it_still_needs_a_use() {
        let rider = SpendOn::When(Box::new(scry_rider(chosen_creature())));
        let rider_alone = [rider.clone()];
        assert!(!rider.restricts());
        // A rider whose spells ask for a chosen type is dropped without one; the mana is still unrestricted.
        assert_eq!(resolve_uses(&rider_alone, None), Some(Vec::new()));
        let chosen = elf();
        let kept = resolve_uses(&rider_alone, Some(&chosen)).unwrap();
        assert!(matches!(
            &kept[..],
            [SpendOn::When(r)] if r.spell.subtypes == [elf()] && !r.spell.chosen_type
        ));
        // A restriction that cannot be satisfied is not made satisfiable by a rider beside it.
        let both = [SpendOn::Spell(chosen_creature()), rider];
        assert_eq!(resolve_uses(&both, None), None);
        assert_eq!(SpendOn::riders(&kept).count(), 1);
    }

    #[rstest]
    #[case::colored(r#"{"facts":["Colored"]}"#, 1, false, false, false, true)]
    #[case::colorless_is_not_colored(r#"{"facts":["Colored"]}"#, 0, false, false, false, false)]
    #[case::no_x(r#"{"facts":["NoXInCost"]}"#, 2, false, false, false, true)]
    #[case::x_refused(r#"{"facts":["Colored","NoXInCost"]}"#, 2, true, false, false, false)]
    #[case::monocolored(r#"{"facts":["Monocolored"]}"#, 1, false, false, false, true)]
    #[case::two_colors_are_not_monocolored(
        r#"{"facts":["Monocolored"]}"#,
        2,
        false,
        false,
        false,
        false
    )]
    #[case::equip(r#"{"facts":["Equip"]}"#, 0, false, true, false, true)]
    #[case::another_ability(r#"{"facts":["Equip"]}"#, 0, false, false, false, false)]
    #[case::disturb(r#"{"facts":["Disturb"]}"#, 1, false, false, true, true)]
    #[case::cast_from_a_hand(r#"{"facts":["Disturb"]}"#, 1, false, false, false, false)]
    fn the_r405_facts_read_colors_x_equip_and_disturb(
        #[case] json: &str,
        #[case] colors: u8,
        #[case] x_in_cost: bool,
        #[case] equip: bool,
        #[case] disturb: bool,
        #[case] holds: bool,
    ) {
        let filter: SpendFilter = serde_json::from_str(json).unwrap();
        let spell = SpendTraits {
            colors,
            x_in_cost,
            equip,
            disturb,
            ..SpendTraits::default()
        };
        assert_eq!(filter.holds(&spell), holds);
    }

    #[rstest]
    #[case::an_elf(&["Elf"], true)]
    #[case::a_human(&["Human"], false)]
    #[case::a_human_elf(&["Human", "Elf"], false)]
    #[case::no_type(&[], true)]
    fn a_filter_refuses_the_subtypes_it_lacks(#[case] subtypes: &[&str], #[case] holds: bool) {
        let filter: SpendFilter =
            serde_json::from_str(r#"{"types":["Creature"],"not_subtypes":["Human"]}"#).unwrap();
        assert_eq!(
            filter.holds(&traits(&[CardType::Creature], &[], subtypes, 1)),
            holds
        );
    }

    #[rstest]
    #[case::the_color_chosen(Some(Color::Red), &[Color::Red], true)]
    #[case::another_color(Some(Color::Red), &[Color::Green], false)]
    #[case::no_color_chosen(None, &[Color::Red], false)]
    fn a_filter_of_the_chosen_color_holds_for_that_color_once_resolved(
        #[case] chosen: Option<Color>,
        #[case] colors: &[Color],
        #[case] holds: bool,
    ) {
        let filter: SpendFilter =
            serde_json::from_str(r#"{"chosen_color":true,"facts":["Monocolored"]}"#).unwrap();
        let spell = SpendTraits {
            colors: u8::try_from(colors.len()).unwrap(),
            color_set: colors.iter().fold(ColorSet::EMPTY, |set, c| set.with(*c)),
            ..SpendTraits::default()
        };
        assert!(!filter.holds(&spell), "unresolved, it holds for nothing");
        let uses = resolve_color(&[SpendOn::Spell(filter)], chosen);
        assert_eq!(
            uses.is_some_and(|uses| matches!(&uses[..], [SpendOn::Spell(f)] if f.holds(&spell))),
            holds
        );
    }

    #[test]
    fn a_rider_remembers_the_permanent_that_made_the_mana() {
        let rider = scry_rider(SpendFilter::of_type(CardType::Creature));
        let entry = rider.entry(None, Some(ObjectId(7))).unwrap();
        assert!(matches!(&entry, SpendOn::When(r) if r.source == Some(ObjectId(7))));
        // Resolving it again keeps the permanent.
        assert_eq!(entry.resolved(None), Some(entry.clone()));
    }
}
