//! Effects: the verbs of the DSL. One variant per engine primitive, so a new mechanic is one variant.

use mtg_core::card::{CardType, Subtype};
use mtg_core::mana::ManaType;
use serde::{Deserialize, Serialize};

use crate::card::TokenSpec;
use crate::cost::Cost;
use crate::did::Action;
use crate::mana::ManaCostX;
use crate::modify::{CastPermission, Duration, GameRule, Modification, SpendAs};
use crate::refs::{Bounds, Pred, Ref, Selector, TargetSpec, ZoneKind};
use crate::spend::{ManaLasts, SpendOn, WhenSpent};
use crate::trigger::{ReplaceBy, ReplaceWhen, TriggerPattern};
use crate::value::{Amount, CastWay, Cmp, Condition, CounterKind, DayNight, StatKind};

/// Which permanents pass in `Effect::R6401PassControl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum R6401Pick {
    /// Every permanent that matches.
    All,
    /// One the controller chooses for each player, from the controller round in the direction.
    ByYou,
    /// One each player chooses for themselves, starting with the controller and going round in the direction.
    ByEach,
}

/// What `Effect::R110ChooseSecretly` chooses.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum R110Secret {
    /// An opponent of the controller.
    Opponent,
    /// One of these creature types.
    CreatureType(Vec<Subtype>),
}

/// The most passes any `RepeatWhile` makes, whatever it writes: a loop that never ends cannot hang a game.
pub const MOST_PASSES: u32 = 1000;

/// The most options a `OneOf` offers.
pub const MOST_OPTIONS: usize = 8;

/// The name a clash binds its opponent to.
pub const W9B_CLASHED: &str = "clashed";

// serde's `skip_serializing_if` hands out a reference, so these take one.
#[allow(clippy::trivially_copy_pass_by_ref)]
pub(crate) const fn is_false(value: &bool) -> bool {
    !*value
}

#[allow(clippy::trivially_copy_pass_by_ref)]
pub(crate) const fn is_zero_u32(value: &u32) -> bool {
    *value == 0
}

/// One die, what a roll that names no number rolls.
const fn c11e_one_die() -> u32 {
    1
}

/// Whether a roll is of one die.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn c11e_is_one_die(dice: &u32) -> bool {
    *dice == 1
}

#[allow(clippy::trivially_copy_pass_by_ref)]
pub(crate) const fn is_true(value: &bool) -> bool {
    *value
}

pub(crate) const fn yes() -> bool {
    true
}

/// How an effect changes the targets of a spell or ability (CR 115.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NewTargets {
    /// "Change the target": the only target of a spell or ability becomes another legal target, or the object `onto` names
    /// ("change the target to ~"), or stays when it can't. One named several times changes in every place (CR 115.9c).
    Another,
    /// "You may choose new targets": each target may become any legal target (CR 115.7b).
    Choose,
    /// "Change a target of it to ~": one target becomes the object `onto` names, if that is a legal target (CR 115.7c).
    One,
    /// "Change the target ... The new target must be a player.": as `Another`, among the players only.
    AnotherPlayer,
    /// "Change that spell's target to another creature.": as `Another`, among the creatures only.
    Clread22AnotherCreature,
    /// "Reselect its target at random": the only target becomes a target chosen at random from among all its legal
    /// targets, the current one included (CR 115.7d).
    Random,
    /// "Reselect the targets at random ... The new targets can't be you or a permanent you control": as `Random`, among
    /// the legal targets other than the effect's controller and the permanents they control; with none, the target stays.
    R113RandomNotYours,
}

/// A phase an effect adds to the turn (CR 500.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PhaseKind {
    /// A beginning phase: untap, upkeep and draw.
    Beginning,
    /// A combat phase.
    Combat,
    /// A main phase, which is a postcombat main phase (CR 505.1a).
    Main,
}

/// Where in a library cards go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Place {
    /// On top.
    Top,
    /// On the bottom.
    Bottom,
    /// Beneath the top `n` cards (`Below(1)` is second from the top); on the bottom of a library with fewer cards
    /// (CR 401.7).
    Below(u32),
    /// Into the library, which is then shuffled.
    Shuffled,
}

/// Who orders several cards put into one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Order {
    /// The player who puts them chooses ("in any order").
    Chosen,
    /// Random order.
    Random,
}

/// What the controller chooses for each kind of counter a `PutCountersOf` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PerKind {
    /// Put the counter or remove one of that kind instead ("put another counter of that kind on it or remove one from
    /// it").
    PutOrRemove,
    /// Put a counter of that kind, a +1/+1 counter instead, or nothing ("you may put your choice of a +1/+1 counter or a
    /// counter of that kind on ~").
    MayPlusOneInstead,
    /// Put a counter of that kind on one of the objects `on` names ("put a counter of that kind on either of those
    /// tokens").
    Cle2OnOneOfThem,
    /// Put a counter of that kind or nothing ("choose a counter on it. You may put an additional counter of that kind on
    /// that permanent").
    May,
}

/// Where a moved object goes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Destination {
    /// Its owner's hand.
    Hand,
    /// Its owner's graveyard.
    Graveyard,
    /// Its owner's command zone (CR 408): "returns each commander they control from the battlefield to the command
    /// zone".
    Command,
    /// The battlefield.
    Battlefield {
        /// Enters tapped.
        #[serde(default, skip_serializing_if = "is_false")]
        tapped: bool,
        /// Enters under this player's control; its owner's when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        under: Option<Ref>,
        /// Enters with its back face up (CR 712.14a), a flip card flipped (CR 710.2); a card of any other layout stays
        /// where it is.
        #[serde(default, skip_serializing_if = "is_false")]
        transformed: bool,
        /// Counters it enters with, each kind with its number (undying: one +1/+1 counter).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        counters: Vec<(CounterKind, u32)>,
    },
    /// The battlefield face down (CR 708.3): a 2/2 creature with nothing else that its controller alone may look at,
    /// turned face up only for its morph, megamorph or disguise cost.
    BattlefieldFaceDown {
        /// Enters under this player's control; its owner's when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        under: Option<Ref>,
    },
    /// The battlefield face down under its owner's control with the characteristics the effect lists (CR 708.2): a creature
    /// of this power and toughness with these abilities and nothing else ("It's a 3/3 creature with ..."), which are its
    /// copiable values; an instant or sorcery card enters too.
    R6008FaceDownAs {
        /// Its power.
        power: i32,
        /// Its toughness.
        toughness: i32,
        /// Its abilities.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        rules: Vec<crate::ability::Ability>,
        /// The card's name is noted on the permanent ("Note the name of ..."), for `Effect::R6008CopyNoted`; a copy of
        /// the permanent does not know it.
        #[serde(default, skip_serializing_if = "is_false")]
        note_name: bool,
    },
    /// Its owner's library.
    Library {
        /// Top, bottom or shuffled in.
        place: Place,
        /// Who orders several cards.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<Order>,
    },
    /// The battlefield under its owner's control, attached to the permanent a reference names ("onto the battlefield
    /// attached to that creature"): an Aura that may not enchant it stays where it was, an Equipment or Fortification
    /// that may not be attached to it comes in unattached.
    BattlefieldAttached {
        /// The permanent or player it is attached to; an Aura that enchants players enters attached to a player it may
        /// enchant.
        to: Ref,
        /// Enters with its back face up (CR 712.14a); its back face is what it enchants.
        #[serde(default, skip_serializing_if = "is_false")]
        transformed: bool,
        /// Enters under this player's control; its owner's when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        under: Option<Ref>,
        /// An Equipment or Fortification that may not be attached to it stays where it was too ("to the battlefield
        /// attached to enchanted creature").
        #[serde(default, skip_serializing_if = "is_false")]
        or_stays: bool,
    },
    /// The battlefield under its owner's control as an object with these changes from the moment it enters, for as long
    /// as it stays ("return it to the battlefield. It's an Aura enchantment with enchant creature you control and ...,
    /// and it loses all other abilities"): an Aura enchants a permanent its controller chooses among those it may
    /// enchant as it is, and stays where it was when there is none (CR 303.4g, 400.7).
    R6502BattlefieldAs {
        /// What it is as it enters.
        becomes: Vec<Modification>,
        /// Counters it enters with, each kind with its number, counted as it moves ("with X additional +1/+1 counters on
        /// it", CR 122.6).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        r110_counters: Vec<(CounterKind, Amount)>,
        /// Counters it enters with only when it matches the selector on the battlefield, counted as it moves.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        r122_typed_counters: Vec<(Selector, CounterKind, Amount)>,
        /// Enters under this player's control; its owner's when absent ("return this card to the battlefield under your
        /// control as a non-Aura enchantment").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        under: Option<Ref>,
        /// Enters tapped.
        #[serde(default, skip_serializing_if = "is_false")]
        tapped: bool,
        /// Enters face down (CR 708.3), the changes on top of what a face-down permanent is ("return it to the
        /// battlefield face down. It's a Forest land.").
        #[serde(default, skip_serializing_if = "is_false")]
        face_down: bool,
    },
    /// The battlefield under its owner's control, tapped, with the number and kind of counters an earlier
    /// `Effect::R122NoteCounters` noted under the name ("return that exiled card to the battlefield under its owner's
    /// control tapped with the noted number and kind of counters on it", CR 122.6).
    R122BattlefieldNoted {
        /// The name of the note.
        noted: String,
    },
    /// The battlefield under its owner's control, where an Aura enters attached only to a permanent the selector matches
    /// among those it may enchant, chosen by its controller, and stays where it was when there is none ("Only creatures
    /// can be enchanted this way."); any other card enters as usual.
    BattlefieldEnchanting {
        /// What the Aura may enchant this way.
        only: Selector,
    },
}

/// Mana an effect adds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Produce {
    /// This mana, as printed (`{C}{C}`).
    Fixed(Vec<ManaType>),
    /// This many mana of any one color, chosen when added ("X mana of any one color, where X is the number of Allies you
    /// control"); a count that is not a fixed number is counted when the mana is added.
    AnyColor(Amount),
    /// One mana of a type chosen when added from at least two ("Add {W} or {U}").
    OneOf(Vec<ManaType>),
    /// All the mana of one list, the list chosen when added from at least two ("Add {W}{W}, {W}{U}, or {U}{U}").
    OneOfLists(Vec<Vec<ManaType>>),
    /// This many mana of the color chosen as the source entered the battlefield.
    ChosenColor(u32),
    /// One mana of this type or of the color chosen as the source entered the battlefield ("Add {R} or one mana of the chosen color").
    OrChosenColor(ManaType),
    /// This many mana of any one color in the identity of the controller's commander.
    CommanderIdentity(u32),
    /// This many mana of any one color that an object matching the selector could produce ("any type" adds colorless).
    ProducedBy {
        /// The objects whose mana abilities are looked at.
        among: Selector,
        /// How many mana.
        count: u32,
        /// Colorless counts as a type ("any type that a land you control could produce").
        #[serde(default, skip_serializing_if = "is_false")]
        colorless: bool,
    },
    /// One mana of a type the permanent tapped for mana produced; only in a triggered mana ability (CR 605.1b).
    OfTapped,
    /// Mana equal to the mana cost of the object the reference names: colorless for generic mana, nothing for {X}, and
    /// one of its colors chosen for a symbol of several ("add mana equal to enchanted permanent's mana cost").
    CostOf(Ref),
    /// [`Produce::CostOf`] for the colored symbols alone.
    ClpColoredCostOf(Ref),
    /// One mana of each color among the objects the selector picks ("For each color among permanents you control, add
    /// one mana of that color"); none while they have no color.
    EachColorAmong(Selector),
    /// One mana of any one color among the objects the selector picks, chosen when added ("Add one mana of any color
    /// among legendary permanents you control"); none while they have no color.
    AnyColorAmong(Selector),
    /// One mana of any color chosen as the controller drafted cards named like the source ("Add one mana of any color
    /// chosen as you drafted cards named ~"); none in a game without a draft, where no color was chosen (Paliano ruling).
    DraftedColors,
    /// One mana of either of the colors circled for the source as its deck was built (`Ability::CircleColors`), those of
    /// the permanent it copies for a copy; none when no color was circled ("Add one mana of either of the circled colors").
    Circled,
    /// One more mana of each type for each unspent mana of that type in the player's pool, restricted mana counted too;
    /// the mana added has no restriction ("Double the amount of each type of unspent mana you have", Doubling Cube
    /// rulings; the type of mana is its color or colorless).
    R6501UnspentDoubled,
    /// This many mana of one type chosen when added from at least two ("Add X {G} or X {W}, where X is ..."); the
    /// count is counted when the mana is added.
    R112OneOfCount {
        /// The types to choose from.
        among: Vec<ManaType>,
        /// How many mana of the chosen type.
        count: Amount,
    },
    /// The mana the source last noted (`Effect::R112NoteManaSpent`): one mana of its last noted type ("Add one mana of
    /// this artifact's last noted type"), or with `amount` the noted type and amount ("Add this artifact's last noted
    /// type and amount of mana"); nothing while it noted none.
    R112Noted {
        /// All the noted mana, not one of its type.
        #[serde(default, skip_serializing_if = "is_false")]
        amount: bool,
    },
    /// Mana of one color chosen when added, as many as the controller's devotion to that color (CR 700.5): "Choose a
    /// color. Add an amount of mana of that color equal to your devotion to that color."
    Devotion,
    /// The first mana, or the second when the condition holds as the mana is added ("Add {G}. If you control four or more
    /// creatures, add {G}{G} instead."); neither is itself a replacement.
    Instead {
        /// What is added when the condition does not hold.
        base: Box<Produce>,
        /// The condition for the second.
        when: Condition,
        /// What is added in its place when the condition holds.
        instead: Box<Produce>,
    },
    /// This many mana, each of a type chosen when added from `among` or, with none listed, from the five colors ("two mana
    /// in any combination of colors", "X mana in any combination of {R} and/or {G}"). A count of the X announced is the X
    /// of the cost of the ability that adds it.
    AnyCombination {
        /// How many mana.
        count: Amount,
        /// The types to pick from; none means the five colors.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        among: Vec<ManaType>,
    },
}

impl Produce {
    /// "Two mana of any one color and two mana of any other color": one list for each pair of distinct colors, each
    /// color twice, in WUBRG order.
    pub fn two_pairs_of_colors() -> Self {
        let Produce::OneOfLists(lists) = Produce::two_different_colors() else {
            return Produce::two_different_colors();
        };
        Produce::OneOfLists(
            lists
                .into_iter()
                .map(|pair| pair.iter().flat_map(|color| [*color, *color]).collect())
                .collect(),
        )
    }

    /// "Two mana of different colors": one list for each pair of distinct colors, in WUBRG order.
    pub fn two_different_colors() -> Self {
        let colors = [
            ManaType::White,
            ManaType::Blue,
            ManaType::Black,
            ManaType::Red,
            ManaType::Green,
        ];
        let mut lists = Vec::new();
        for (at, first) in colors.iter().enumerate() {
            for second in &colors[at + 1..] {
                lists.push(vec![*first, *second]);
            }
        }
        Produce::OneOfLists(lists)
    }
}

/// What a created token is.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum TokenRef {
    /// A predefined token by its id in `cards/tokens/` (`treasure`).
    Named(String),
    /// A token described by the effect.
    Custom(Box<TokenSpec>),
    /// A token that is a copy of the card with this name ("Create a Tarmogoyf token"): the card's front face as printed,
    /// taken from the cards the game can conjure; a name the game cannot resolve makes no token.
    Card(String),
    /// An X/X token whose size is an amount counted as the token is created ("an X/X black Horror creature token, where X
    /// is this creature's power"); the description leaves out its power and toughness.
    Sized {
        /// Its power, and its toughness too unless `toughness` is given.
        size: Amount,
        /// Its toughness when it differs from `size`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        toughness: Option<Amount>,
        /// The rest of the token.
        token: Box<TokenSpec>,
    },
    /// An X/X creature token of the colour and creature type its source chose as the source entered ("an X/X creature
    /// token of the chosen color and type"); none when the source chose no colour and type.
    R4700OfChosen {
        /// Its power and toughness.
        size: Amount,
    },
    /// A token that is a copy of the referenced object, with exceptions.
    CopyOf {
        /// The object copied.
        of: Ref,
        /// Changes the copy has ("except it's a Zombie in addition").
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        except: Vec<Modification>,
        /// The copy has no mana cost ("except it's a white Zombie with no mana cost", CR 702.128).
        #[serde(default, skip_serializing_if = "is_false")]
        no_mana_cost: bool,
    },
    /// A token that enters with counters its copiable values know nothing of ("The token enters with X +1/+1 counters on
    /// it", CR 122.6): the number is counted once, before any token enters.
    EntersWith {
        /// The token.
        token: Box<TokenRef>,
        /// The kind of the counters.
        counter: CounterKind,
        /// How many of them.
        count: Amount,
    },
    /// A described token that also has every triggered ability the cards `of` names print, as they are now, as part of
    /// its copiable values ("Create Vecna, a legendary 8/8 black Zombie God creature token with indestructible and all
    /// triggered abilities of the exiled cards").
    P158WithTriggersOf {
        /// The token without the abilities it takes.
        token: Box<TokenSpec>,
        /// The cards whose triggered abilities it has, each reference read in turn ("the exiled cards": those the cost
        /// exiled and the source itself).
        of: Vec<Ref>,
    },
}

/// What damage beyond lethal does (CR 120.10): damage dealt to a creature, planeswalker or battle beyond what is lethal to it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Excess {
    /// The name the number of excess damage is kept under, for `Amount::Bound` in the steps after it.
    #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
    pub bind: Option<String>,
    /// Who is dealt the excess damage instead of the recipient: only the lethal part goes to the recipient.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Ref>,
}

/// One option of a modal spell or ability, with its own targets.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mode {
    /// A short name for prompts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The mode's targets; `Target(i)` in its effects refers to these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<TargetSpec>,
    /// What the mode does.
    pub effects: Vec<Effect>,
}

/// One row of the table of a die roll: what happens for the totals from `from` to `to`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DieRow {
    /// The lowest total of the row.
    pub from: u32,
    /// The highest total of the row; none when there is no highest ("15+").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<u32>,
    /// What the row does.
    pub effects: Vec<Effect>,
}

/// What a `Planechase` effect does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlanarAct {
    /// "planeswalk": the controller moves to the next plane.
    Planeswalk,
    /// "chaos ensues": the chaos abilities of the face-up plane trigger.
    ChaosEnsues,
    /// "roll the planar die" (CR 901.9): only a Planechase game has the die's results act (the ruling of Fractured
    /// Powerstone: "In non-Planechase games, Fractured Powerstone's second ability will have no effect.").
    RollPlanarDie,
}

/// What the players of a `Vote` vote for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum VoteFor {
    /// Named choices ("votes for time or knowledge"): each name is bound to the players who voted for it, once for each
    /// of their votes, so the size of a name is the number of votes the choice got.
    Named(Vec<String>),
    /// The players or objects a reference names ("votes for a nonland permanent you don't control").
    Of(Ref),
    /// A player other than the voter ("each player secretly votes for another player").
    AnotherPlayer,
}

/// What each player keeps the fewest of in an `Effect::Balance`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Balanced {
    /// The permanents they control that match; the rest are sacrificed.
    Permanents(Selector),
    /// The cards in their hand; the rest are discarded.
    Hand,
}

/// What becomes of the face-down pile of an `Effect::FaceDownPile` once it is shuffled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PileFate {
    /// "then manifest those cards".
    Manifest,
    /// "then cloak those cards", with "They enter tapped." when `tapped`.
    Cloak {
        /// The permanents enter tapped.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        tapped: bool,
    },
    /// "put it back on top of your library".
    OnTop,
    /// The pile stays in exile face down, for no player to look at (CR 406.3), and the source keeps it in its shuffled
    /// order ("exile them in a face-down pile, and shuffle that pile"): `Ref::R406PileTop` reads its top card.
    R406Kept,
}

/// What an `Effect::ChooseValue` asks a player for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ValueKind {
    /// A colour.
    Color,
    /// One or more colours ("the color or colors of your choice"), each at most once.
    Colors,
    /// A creature type.
    CreatureType,
    /// A card type.
    CardType,
    /// A land type (CR 205.3i).
    LandType,
    /// A basic land type: Plains, Island, Swamp, Mountain or Forest (CR 205.3i).
    BasicLandType,
    /// A land type other than the basic ones (CR 205.3i): "choose a nonbasic land type".
    NonbasicLandType,
    /// A planeswalker type (CR 205.3j): "choose a planeswalker type".
    R114PlaneswalkerType,
    /// The name of a card of the game that the selector matches (CR 201.3); an empty selector is any card.
    CardName(Selector),
    /// A whole number from the first amount to the second, read when the choice is made.
    Number(Amount, Amount),
    /// One of these words ("choose odd or even").
    Options(Vec<String>),
    /// One of these card types ("choose a permanent type", "choose creature or land").
    CardTypeOf(Vec<CardType>),
    /// A creature type other than these ("choose a creature type other than Wall").
    CreatureTypeExcept(Vec<String>),
    /// A color word or a basic land type, the word a text change replaces (CR 612): "one color word or one basic land type".
    ColorOrBasicLandType,
    /// A word of the kind of the one chosen under this name, other than it: the word a text change writes ("with another").
    LikeChosen(String),
    /// A creature type the source has not noted (`Effect::R112NoteChosen`): "a creature type that hasn't been noted for
    /// this Saga".
    R112CreatureTypeNotNoted,
    /// One of the creature types of the first object the reference names that the source has not noted
    /// (`Effect::R112NoteChosen`): "note one of its creature types that hasn't been noted for Volo's Journal".
    R113CreatureTypeOfNotNoted(crate::refs::Ref),
    /// One of these words that the source has not noted (`Effect::R112NoteChosen`): "choose a card name that hasn't been
    /// chosen from among Disenchant, Braingeyser, ..."; nothing is chosen once every word is noted.
    OptionsNotNoted(Vec<String>),
    /// A letter of the English alphabet ("choose a letter"), remembered as a word of one lowercase letter.
    Letter,
    /// A sector of space sculptor: alpha, beta or gamma ("the sector of your choice"), remembered as its word.
    P170aSector,
    /// One of the spells the player `caster` names cast this turn that the selector matches as cast ("one of those sorcery
    /// spells"), remembered as the damage it dealt this turn after prevention.
    R111SpellDamage {
        /// The player whose spells are offered.
        caster: Ref,
        /// The spells offered, as they were cast.
        filter: Selector,
    },
}

/// The event of a permanent `what` names regenerating, which `Effect::Regenerate` waits for by its own shield.
pub fn regenerates(what: &Ref) -> TriggerPattern {
    let named = if *what == Ref::This {
        Pred::This
    } else {
        Pred::Is(what.clone())
    };
    TriggerPattern::Did {
        action: Action::Regenerated,
        who: Ref::each_player(),
        what: Selector(vec![named]),
    }
}

/// Who may pay what to call a delayed trigger off: once, any time they have priority before its event, a special action
/// that does not use the stack (CR 116.2).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnlessPaid {
    /// Who may pay, read as the trigger is set up.
    pub who: Ref,
    /// The mana.
    pub cost: ManaCostX,
}

/// One instruction of a spell or ability. Optional fields have defaults: `who` is the
/// controller, an `Amount` is one, `source` is the ability's source.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Effect {
    /// The player draws cards.
    Draw {
        /// Who draws.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The name the drawn cards are bound to, as the cards they become, for the steps after it.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// The player discards cards of their choice, or at random.
    Discard {
        /// Who discards.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// Cards are chosen at random.
        #[serde(default, skip_serializing_if = "is_false")]
        random: bool,
        /// Which cards of the hand may be chosen ("discard a creature card"); any card when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter: Option<Selector>,
        /// The player who chooses the cards from the hand ("you choose a card from it"); the discarding player when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Ref>,
        /// The player may take fewer, even none ("discard up to two cards", "you may choose a nonland card").
        #[serde(default, skip_serializing_if = "is_false")]
        optional: bool,
        /// The name the discarded cards are bound to, as the objects they become in their graveyards (CR 400.7), for the
        /// steps that count them ("the greatest number of cards a player discarded this way").
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// The player mills cards.
    Mill {
        /// Who mills.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The name the objects are bound to, as the objects they become, for the steps after it.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// The player scries (CR 701.22).
    Scry {
        /// Who scries.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many cards.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// The controller looks at the top cards of a library and binds them.
    LookAtTop {
        /// Whose library.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many cards.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The name the cards are bound to.
        #[serde(rename = "as")]
        bind: String,
    },
    /// A player the effect names, not its controller, looks at the top cards of a library and only they learn them
    /// ("target opponent looks at the top four cards of your library").
    PlayerLooksAtTop {
        /// Who looks.
        who: Ref,
        /// Whose library.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        of: Ref,
        /// How many cards.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The name the cards are bound to.
        #[serde(rename = "as")]
        bind: String,
    },
    /// A player the effect names puts cards back on top of their owners' libraries in any order ("that player looks at the
    /// top three cards of your library, then puts them back in any order"): that player orders the cards of each library.
    ClePutBack {
        /// Who puts them back.
        who: Ref,
        /// The cards.
        what: Ref,
    },
    /// The controller looks at the whole hand of each player the reference names; only they learn the cards.
    LookAtHand {
        /// Whose hand.
        of: Ref,
        /// Only these cards of it ("look at a card at random in target player's hand"); the whole hand when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        only: Option<Ref>,
    },
    /// The controller looks at each face-down permanent the reference names (CR 708.5): only they learn what it is, and
    /// they may identify it for as long as it stays that object; a face-up one is passed over.
    LookAtFaceDown {
        /// What is looked at.
        what: Ref,
    },
    /// The objects are revealed to every player.
    Reveal {
        /// What is revealed.
        what: Ref,
    },
    /// The player searches a zone for cards and binds those they find (CR 701.23).
    Search {
        /// Who searches.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// Whose zone is searched when it is not the searcher's own ("search target opponent's library"); exactly one player,
        /// the searcher sees the matches and chooses. Absent: the searcher's own.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        of: Option<Ref>,
        /// Whose zone: their library unless the zone says otherwise.
        #[serde(
            default = "ZoneKind::library",
            skip_serializing_if = "ZoneKind::is_library"
        )]
        zone: ZoneKind,
        /// More zones of the searcher that are searched with `zone` ("your library, hand, and/or graveyard"): the searcher
        /// chooses which of them to search, and finds the cards among those zones (CR 701.23). With `of` all of them are
        /// searched ("your library and graveyard" is `of` the searcher).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        also: Vec<ZoneKind>,
        /// What the cards must be.
        filter: Selector,
        /// How many may be found.
        #[serde(default, skip_serializing_if = "Bounds::is_one")]
        count: Bounds,
        /// The cards are revealed.
        #[serde(default, skip_serializing_if = "is_false")]
        reveal: bool,
        /// The cards found have different names ("up to three Aura cards with different names").
        #[serde(default, skip_serializing_if = "is_false")]
        distinct: bool,
        /// What no two of the cards found may share beside the name ("with different powers"), in one zone only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        differ: Option<crate::refs::TargetSet>,
        /// The name the found cards are bound to.
        #[serde(rename = "as")]
        bind: String,
    },
    /// The player chooses some of a bound set and binds the choice (and optionally the rest). Several players named each
    /// choose, but `Opponents` choosing from one set (no `Ref::Chooser` in `from`) is "an opponent": the controller picks
    /// which one chooses.
    Choose {
        /// Who chooses.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The objects chosen from.
        from: Ref,
        /// How many.
        #[serde(default, skip_serializing_if = "Bounds::is_one")]
        count: Bounds,
        /// The name the chosen objects are bound to.
        #[serde(rename = "as")]
        bind: String,
        /// The name the objects not chosen are bound to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rest_as: Option<String>,
        /// What no two chosen objects may share ("with different powers", "with different names"); anything when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        differ: Option<crate::refs::TargetSet>,
    },
    /// The player chooses any number of the objects `from` names whose powers or mana values add up to at most the total
    /// `within` names ("chooses any number of creatures they control with total power 4 or less"; a negative power
    /// subtracts) and binds the choice, and the rest to `rest_as`. Several players choose in turn order, each from their
    /// own when `from` names `Ref::Chooser`, and what they chose is bound together.
    ChooseWithin {
        /// Who chooses.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The objects chosen from.
        from: Ref,
        /// The total: `TotalPowerAtMost` or `TotalManaValueAtMost`.
        within: crate::refs::TargetSet,
        /// The name the chosen objects are bound to.
        #[serde(rename = "as")]
        bind: String,
        /// The name the objects not chosen are bound to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rest_as: Option<String>,
    },
    /// A player chooses a value that is not an object or a player and the resolution remembers it under the name:
    /// `Pred::ChosenAs` and `Amount::ChosenAs` read it. A player with one option (or none) is not asked. Several players
    /// each choose one of the options, in turn order from the active player (CR 101.4), and each choice is remembered
    /// for its player (`Pred::R6600OnlyControllersColor`).
    ChooseValue {
        /// Who chooses; exactly one player.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// What is chosen.
        kind: ValueKind,
        /// The name the value is remembered under.
        #[serde(rename = "as")]
        bind: String,
    },
    /// Cards of a public zone, or players ("choose an opponent at random"), are picked at random, with the game's
    /// random source, and the pick is bound; fewer are picked when the set holds fewer.
    ChooseAtRandom {
        /// The objects picked from.
        from: Ref,
        /// How many are picked.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The name the picked objects are bound to.
        #[serde(rename = "as")]
        bind: String,
    },
    /// The player shuffles their library.
    Shuffle {
        /// Who shuffles.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// Objects change zones.
    Move {
        /// What moves.
        what: Ref,
        /// Where it goes.
        to: Destination,
        /// The name the objects are bound to, as the objects they become, for the steps after it.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Destroys permanents (CR 701.8).
    Destroy {
        /// What is destroyed.
        what: Ref,
        /// They can be regenerated; `false` for "can't be regenerated".
        #[serde(default = "yes", skip_serializing_if = "is_true")]
        regenerate: bool,
        /// The name the objects are bound to, as the objects they become, for the steps after it.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Assimilates the objects (the Star Trek keyword action): a card is put onto the battlefield under the controller's
    /// control with a +1/+1 counter, a permanent changes control to them for good and gets a +1/+1 counter; either becomes
    /// a Borg artifact creature that loses all other creature types, for good.
    R116Assimilate {
        /// What is assimilated.
        what: Ref,
    },
    /// Regenerates permanents (CR 701.19): until end of turn, the next time each would be destroyed it is tapped,
    /// loses its damage and leaves combat instead.
    Regenerate {
        /// The permanents given a regeneration shield.
        what: Ref,
        /// What happens when one regenerates this way, by this shield and no other ("when it regenerates this way, put a
        /// +1/+1 counter on it"): a delayed trigger, `Triggering` the permanent.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        then: Vec<Effect>,
    },
    /// Removes creatures from combat (CR 506.4): an attacker stops attacking, a blocker stops blocking; nothing else
    /// about them changes.
    RemoveFromCombat {
        /// The creatures that leave combat.
        what: Ref,
        /// The attackers they were blocking that no other creature blocked this combat become unblocked ("Creatures
        /// it was blocking that had become blocked by only that creature this combat become unblocked.").
        #[serde(default, skip_serializing_if = "is_false")]
        unblock: bool,
    },
    /// Each creature `what` names blocks an attacking creature the effect's controller chooses among those it could
    /// block (CR 509.1h, 506.4): "then it blocks an attacking creature of your choice"; none when `optional` and the
    /// controller chooses none ("You may have it block an attacking creature of your choice."). It is no declaration:
    /// the blocker's "blocks" abilities trigger, and the attacker's "becomes blocked" ones only if it was unblocked.
    R6400Block {
        /// The creatures that block.
        what: Ref,
        /// The controller may choose no attacker.
        #[serde(default, skip_serializing_if = "is_false")]
        optional: bool,
    },
    /// Two blocking creatures trade what they block (CR 506.4, 509.1h): "If each of those creatures could block all
    /// creatures that the other is blocking, remove both of them from combat. Each one then blocks all creatures the other
    /// was blocking." The check reads evasion, protection, tapped creatures and how many creatures each may block; the new
    /// blocks are no declaration, so the blockers' "blocks" abilities trigger and their attackers stay blocked.
    R115ExchangeBlocks {
        /// The two blocking creatures; anything but two blocking creatures does nothing.
        what: Ref,
    },
    /// Two blocked attackers trade their blockers (CR 509.1h): "If each of those creatures could be blocked by all
    /// creatures that the other is blocked by, each creature that's blocking exactly one of those attacking creatures stops
    /// blocking it and is blocking the other attacking creature." Nothing triggers on the change.
    R115ExchangeBlockers {
        /// The two attacking creatures; anything but two attacking creatures does nothing.
        what: Ref,
    },
    /// Puts creatures that just entered the battlefield into combat blocking an attacking creature (CR 509.1h): "you may
    /// put a creature card from your hand onto the battlefield blocking that creature". They were never declared as
    /// blockers, so nothing triggers on their block; the attacker is blocked from then on.
    R115JoinBlock {
        /// The creatures that block.
        what: Ref,
        /// The attacking creature they block; nothing joins once it no longer attacks.
        blocking: Ref,
    },
    /// The step a `ReplaceWhen::R115BeginStep` replacement is about is skipped (CR 614.10b): the step after it begins in
    /// its place ("you may skip that step instead").
    R115SkipStep {
        /// The step that is skipped.
        step: crate::trigger::Step,
    },
    /// The players lose all unspent mana (CR 106.4), whatever it lasts for: "that player loses all unspent mana".
    LoseUnspentMana {
        /// Whose mana pools empty.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// The players activate a mana ability of each land they control (CR 605): of a land with several, or with a choice
    /// of mana, its controller chooses which; a land none of whose mana abilities can be activated now adds nothing
    /// ("target player activates a mana ability of each land they control").
    R119ActivateLandMana {
        /// Who activates.
        who: Ref,
    },
    /// Keeps the cards spliced onto the spells the reference names (CR 702.47) under a name, as they are when the step
    /// runs, so steps after a counter still read them ("each card with the same name as a card spliced onto that spell").
    R119BindSpliced {
        /// The spells.
        of: Ref,
        /// The name the spliced cards are kept under.
        #[serde(rename = "as")]
        bind: String,
    },
    /// For each color among the objects `colors_of` picks, read as the step begins, the player may choose one object of
    /// that color among those `from` names that no earlier color took; all the chosen are bound together ("For each of
    /// those colors, you may exile a card of that color from among the revealed cards").
    R120ChooseEachColor {
        /// Who chooses.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The objects whose colors are read.
        colors_of: Selector,
        /// The objects chosen from.
        from: Ref,
        /// The name the chosen objects are bound to.
        #[serde(rename = "as")]
        bind: String,
    },
    /// The players lose all unspent mana and the controller of the effect adds the mana lost this way, each mana keeping
    /// what it may be spent on ("that player loses all unspent mana and you add the mana lost this way").
    R119DrainMana {
        /// Whose mana is taken.
        from: Ref,
    },
    /// Puts objects into their owners' libraries just beneath the top `below` cards ("just beneath the top X cards of
    /// that library"), the number worked out as the step runs; a library with fewer cards takes them at the bottom.
    PutBeneathTop {
        /// What is put.
        what: Ref,
        /// How many cards stay above them.
        below: Amount,
    },
    /// Attacking creatures become blocked (CR 509.1h), even those that can't be blocked: each one not yet blocked is
    /// blocked by no creature, so it deals no combat damage unless it has trample, and "becomes blocked" triggers.
    BecomeBlocked {
        /// The attacking creatures.
        what: Ref,
    },
    /// Exiles objects.
    Exile {
        /// What is exiled.
        what: Ref,
        /// The name the exiled objects are bound to, as the objects they become in exile (CR 400.7), for the steps that
        /// return them ("exile this Saga, then return it").
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
        /// How long they stay: `WhileSourceOnBattlefield` is "until ~ leaves the battlefield" (CR 610.3), when each returns
        /// to the battlefield under its owner's control as a new object; none exiles them for good.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration: Option<Duration>,
    },
    /// The player puts the top cards of a library onto the battlefield face down as 2/2 creatures they control (manifest,
    /// CR 701.40a); each can be turned face up for its mana cost if it is a creature card.
    Manifest {
        /// Who manifests and controls the permanents.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many cards.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// Whose library the cards come from: their own unless the effect names another player's ("that player's library").
        #[serde(rename = "library", default, skip_serializing_if = "Option::is_none")]
        from: Option<Ref>,
        /// The cards put down in place of the top of a library ("cloak a card from your hand"): the named cards, from the
        /// zone they are in; `count` and `from` are not read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cards: Option<Ref>,
        /// The name the permanents are bound to, as the objects they become on the battlefield.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Exiles the objects face down and they become foretold ("exile it face down. It becomes foretold."): each owner may
    /// cast theirs on a later turn for its foretell cost. This is not foretelling (CR 702.143b).
    BecomeForetold {
        /// What is exiled.
        what: Ref,
    },
    /// Exiles the objects `what` names and the top `top` cards of the controller's library in a face-down pile, shuffles
    /// that pile, then manifests or cloaks its cards in the shuffled order or puts it on top of the controller's library.
    /// With `whole` nothing happens unless every object named is still there and the library holds `top` cards ("If you
    /// do"). An object named that is gone is left out.
    FaceDownPile {
        /// The objects exiled with the cards of the library.
        what: Ref,
        /// How many cards from the top of the controller's library join them.
        #[serde(default = "Amount::zero", skip_serializing_if = "Amount::is_zero")]
        top: Amount,
        /// What becomes of the pile.
        then: PileFate,
        /// Nothing happens unless the whole pile can be exiled.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        whole: bool,
    },
    /// As `Manifest`, and each permanent has ward {2} (cloak, CR 701.58a).
    Cloak {
        /// Who cloaks and controls the permanents.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many cards.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// Whose library the cards come from: their own unless the effect names another player's.
        #[serde(rename = "library", default, skip_serializing_if = "Option::is_none")]
        from: Option<Ref>,
        /// The cards put down in place of the top of a library ("cloak a card from your hand"): the named cards, from the
        /// zone they are in; `count` and `from` are not read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cards: Option<Ref>,
        /// The name the permanents are bound to, as the objects they become on the battlefield.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Exiles objects face down, linked to the source of the effect: the permanent hides them (hideaway, CR 702.75a), or,
    /// with `held`, the player whose effect it is alone looks at them for as long as they lie in exile, or, with `sealed`,
    /// no player does.
    ExileHidden {
        /// What is exiled face down.
        what: Ref,
        /// Only the player whose effect it is looks at them, whatever becomes of the source (not hideaway).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        held: bool,
        /// No player looks at them (CR 406.3) unless a rule grants a look; never with `held`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        sealed: bool,
        /// The name the cards exiled are bound to, as the objects they become in exile (CR 400.7).
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Exiles the card of the resolving spell encoded on a creature (cipher, CR 702.99a): it lies in exile linked to that
    /// creature, and the link ends when the card leaves exile or the creature leaves the battlefield. Nothing happens
    /// when `what` is no spell card on the stack (a copy of a spell is no card) or `on` names no creature.
    Encode {
        /// The spell card exiled.
        what: Ref,
        /// The creature it is encoded on.
        on: Ref,
    },
    /// Exiles a card from a graveyard haunting a creature (haunt, CR 702.55a): it lies in exile linked to that creature
    /// as it is now. Nothing happens when `what` is no card in a graveyard or `on` names no creature on the battlefield.
    Haunt {
        /// The card exiled.
        what: Ref,
        /// The creature it haunts.
        on: Ref,
    },
    /// The source remembers the objects `what` names in `slot` (Forge: Remember), added to what the slot holds. The memory
    /// belongs to the object that is the source of the ability, is part of the game state and ends when that object
    /// leaves its zone; `Ref::Remembered` reads it. An object that changes zones afterwards is another object and is no
    /// longer remembered, so name objects after a move (a bound result) to remember where they went.
    Remember {
        /// The objects remembered.
        what: Ref,
        /// The name of the memory.
        slot: String,
        /// The player the objects are kept for, each apart ("cards they exiled with ~": `Pred::R114ExiledByThem`); None keeps
        /// them for everyone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        per: Option<Ref>,
        /// The objects whose memory it is, each remembering for itself; None is the source. An ability an effect gives a token
        /// names what that effect did for this token alone, so a copy of the token names nothing (CR 607.5).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ce7_on: Option<Ref>,
    },
    /// The source forgets everything it remembers in `slot` (Forge: Clear Remembered).
    Forget {
        /// The name of the memory.
        slot: String,
    },
    /// The source remembers the number the amount works out to in `slot` (Forge: `RememberAmount`, `RememberRemoved`), added to
    /// what the slot holds; `Amount::Remembered` reads the numbers added up. The numbers of a source are gone when the
    /// resolution that wrote them ends.
    RememberValue {
        /// The number remembered.
        value: Amount,
        /// The name of the memory.
        slot: String,
        /// The player the number is kept for, each apart ("the amount of mana they paid this way"); `Amount::Remembered`
        /// with the same `per` reads it. None keeps one number for everyone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        per: Option<Ref>,
    },
    /// The player sacrifices permanents they control that match, of their choice.
    Sacrifice {
        /// Who sacrifices.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// Which permanents may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The name the objects are bound to, as the objects they become, for the steps after it.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// The player sacrifices as many permanents they control that match as they choose, up to the count ("sacrifice any
    /// number of lands"); none is allowed.
    SacrificeUpTo {
        /// Who sacrifices.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// Which permanents may be chosen.
        filter: Selector,
        /// The most.
        count: Amount,
        /// The name the objects are bound to, as the objects they become, for the steps after it.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Each player in the game chooses as many of what `what` names as the player with the fewest has, in turn order,
    /// then sacrifices or discards the rest, all together: "each player chooses a number of lands they control equal to
    /// the number of lands controlled by the player who controls the fewest, then sacrifices the rest".
    Balance {
        /// The permanents, or the hand, kept.
        what: Balanced,
    },
    /// Counters spells or abilities (CR 701.6).
    Counter {
        /// What is countered.
        what: Ref,
        /// The name the countered spells are bound to, as the cards they become, for the steps after it; abilities are not.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Deals damage.
    DealDamage {
        /// The source of the damage; the ability's source when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<Ref>,
        /// Who or what is dealt damage.
        to: Ref,
        /// How much.
        amount: Amount,
        /// What the damage beyond lethal does (CR 120.10); none when it is dealt as it is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        excess: Option<Excess>,
        /// "The damage can't be prevented" (CR 614.17): no prevention effect applies to this damage.
        #[serde(default, skip_serializing_if = "is_false")]
        unpreventable: bool,
    },
    /// The player gains life.
    GainLife {
        /// Who gains.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How much.
        amount: Amount,
    },
    /// The player loses life.
    LoseLife {
        /// Who loses.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How much.
        amount: Amount,
    },
    /// Adds mana to a pool.
    AddMana {
        /// Whose pool.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The mana.
        mana: Produce,
        /// How many times it is added.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        times: Amount,
        /// What the mana may be spent on, any one of these ("Spend this mana only to cast creature spells"); none means anything.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        only: Vec<SpendOn>,
        /// How long the mana stays in the pool ("Until end of turn, you don't lose this mana as steps and phases end"); left out means until the step ends.
        #[serde(default, skip_serializing_if = "ManaLasts::is_step")]
        lasts: ManaLasts,
        /// What happens when the mana is spent to cast a spell of some kind ("When that mana is spent to cast a creature spell, scry 1"); the mana may still be spent on anything.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        when_spent: Option<Box<WhenSpent>>,
    },
    /// Puts counters on an object or player.
    PutCounters {
        /// Where they go.
        on: Ref,
        /// The kind.
        counter: CounterKind,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The player who puts the counters, when not the controller of the effect ("that player puts a counter on ...",
        /// CR 122.6): replacement effects and triggers that care who puts counters see them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Ref>,
    },
    /// Removes counters from an object or player; one that has fewer loses what it has.
    RemoveCounters {
        /// Where they come from.
        from: Ref,
        /// The kind; counters of any kinds the controller picks one at a time when absent ("Remove three counters from
        /// target permanent").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counter: Option<CounterKind>,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The controller may stop before the count ("Remove up to three counters").
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        up_to: bool,
    },
    /// Removes every counter of every kind from an object or player ("Remove all counters from target creature"), or
    /// every counter of one kind ("remove all gold counters from all creatures").
    RemoveAllCounters {
        /// Where they come from.
        from: Ref,
        /// The one kind removed; every kind when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counter: Option<CounterKind>,
    },
    /// The controller removes any number of counters from among the permanents and players `from` names, one at a time
    /// and of any kinds, and the number removed is kept under the name (`Amount::Bound`): "Remove any number of counters
    /// from among permanents on the battlefield."
    R6701RemoveAmong {
        /// Where they may come from.
        from: Ref,
        /// The name the number removed is kept under.
        #[serde(rename = "as")]
        bind: String,
    },
    /// The permanent spells `spell` names enter the battlefield with `count` additional counters on them, +1/+1 ones unless
    /// `counter` names another kind, as they
    /// resolve (CR 614.1c): "that creature enters with an additional +1/+1 counter on it" after a creature spell is cast.
    SpellEntersWith {
        /// The spells on the stack.
        spell: Ref,
        /// How many counters, worked out now.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The kind of counter ("enters with an additional loyalty counter on it").
        #[serde(
            default = "CounterKind::plus_one",
            skip_serializing_if = "CounterKind::is_plus_one"
        )]
        counter: CounterKind,
    },
    /// Moves counters from one object onto another (CR 122.5); the first object gives up what it has, up to the count.
    /// When `from` names several objects ("from other permanents you control"), each gives up to the count in turn.
    MoveCounters {
        /// The object or objects they leave.
        from: Ref,
        /// The object they go onto.
        to: Ref,
        /// The kind; counters of any kinds when absent, which the controller picks one at a time unless the count
        /// takes every counter there is ("move a counter", "move all counters" with `AnyCounters`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counter: Option<CounterKind>,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The controller picks the counters one at a time and may stop before the count ("move any number of +1/+1
        /// counters", the count being every one there is).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        up_to: bool,
    },
    /// Multiplies the counters an object or player holds: each one gets `factor` times as many, so "double" puts as many
    /// more as there are (CR 122.1).
    MultiplyCounters {
        /// What holds them.
        on: Ref,
        /// The kind; none means each kind it holds ("double the number of each kind of counter").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counter: Option<CounterKind>,
        /// What the number is multiplied by; two doubles it.
        #[serde(default = "two", skip_serializing_if = "is_two")]
        factor: u32,
    },
    /// Puts on an object or player counters of each kind another holds or held as it left ("put its counters on target
    /// creature you control", "for each kind of counter on target permanent, give it another counter of that kind").
    PutCountersOf {
        /// Where they go.
        on: Ref,
        /// Whose kinds are read, as it last existed when it has left.
        of: Ref,
        /// How many of each kind; as many as `of` holds of the kind when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        each: Option<Amount>,
        /// The controller chooses one of the kinds `of` holds and only that kind is put ("choose a counter on target
        /// permanent. Put an additional counter of that kind on that permanent").
        #[serde(default, skip_serializing_if = "is_false")]
        one_kind: bool,
        /// What the controller chooses for each kind in turn instead of putting it as read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        per_kind: Option<PerKind>,
        /// The kinds and numbers read are those the triggering event put, not those `of` holds ("put the same number and
        /// kind of counters on ~"); `of` is then `Triggering`.
        #[serde(default, skip_serializing_if = "is_false")]
        put: bool,
        /// A holder gets a kind only when it holds no counter of that kind ("if it doesn't have a counter of that kind
        /// on it").
        #[serde(default, skip_serializing_if = "is_false")]
        absent_only: bool,
        /// The player who puts the counters, when not the controller of the effect ("they put the same number and kind of
        /// counters on this creature", CR 122.6): replacement effects and triggers that care who puts counters see them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Ref>,
    },
    /// Puts one counter on `on` of a kind chosen at random among `among` that it holds none of ("choose a kind of counter
    /// at random that this creature doesn't have on it from among ..."); nothing when it holds every one.
    PutRandomCounter {
        /// Where the counter goes.
        on: Ref,
        /// The kinds offered.
        among: Vec<CounterKind>,
    },
    /// Taps permanents.
    Tap {
        /// What is tapped.
        what: Ref,
        /// The name the permanents that became tapped are bound to, not those that were tapped already ("creatures tapped
        /// this way").
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Untaps permanents.
    Untap {
        /// What is untapped.
        what: Ref,
    },
    /// The controller chooses to tap or to untap the permanents ("tap or untap target permanent").
    TapOrUntap {
        /// What is tapped or untapped.
        what: Ref,
    },
    /// Phases permanents out (CR 702.26): they are treated as though they don't exist, with what is attached to them,
    /// until they phase in during their controller's next untap step.
    PhaseOut {
        /// What phases out.
        what: Ref,
        /// How long they stay out: `WhileSourceOnBattlefield` is "until ~ leaves the battlefield", when each phases in
        /// and not during an untap step; none is until the next untap step of its controller.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration: Option<Duration>,
        /// "Tap that creature as it phases in this way": each phases in tapped.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        tapped: bool,
        /// "Until you roll a 3 or less while rolling to visit your Attractions": each phases in when the controller rolls
        /// this number or less to visit (CR 701.52), and not in an untap step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        r112_visit_roll: Option<u32>,
        /// How long the permanents phased out this way can't phase in ("Until the end of your next turn, they can't phase
        /// in", "It can't phase in for as long as you control this Saga"): a `Cant` rule of `PhaseIn` over exactly them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        held: Option<Duration>,
    },
    /// One copy of each spell `what` names whose targets are all one player or object, made as `CopySpell` makes it, whose
    /// target is one of the players and objects `onto` names that the spell could target in each place of that one target
    /// (CR 707.10c): the controller of the effect chooses among them, and makes no copy when none could be (Exterminator
    /// Magmarch: "choose one of those permanents. Copy that spell. The copy targets the chosen permanent"; Zevlor). A spell
    /// that has left the stack is copied as it last was.
    R114CopySpellOnto {
        /// The spells copied.
        what: Ref,
        /// The players and objects the copy may target.
        onto: Ref,
    },
    /// Phased-out permanents phase in, each with what phased out with it (CR 702.26): "When The Pandorica becomes untapped
    /// or leaves the battlefield, that permanent phases in." One a rule keeps from phasing in stays out.
    R113PhaseIn {
        /// What phases in.
        what: Ref,
    },
    /// Attaches Auras, Equipment or Fortifications to an object, or Auras that enchant players to a player (CR 701.3).
    Attach {
        /// The permanents attached; each moves to `to` when it can be attached there.
        what: Ref,
        /// The object or player they are attached to.
        to: Ref,
        /// The name the permanents that became attached are bound to, for the steps after it.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Puts a creature that just entered the battlefield into combat, attacking the player or planeswalker the creature that the cost of the ability returned to its owner's hand was attacking (CR 702.49a), or, with no such cost, what its controller chooses among the defenders of their own attack (CR 508.4); it was never declared as an attacker.
    JoinAttack {
        /// The creature that joins the attack.
        what: Ref,
        /// The players and planeswalkers its controller chooses among, in place of what the cost's creature attacked or
        /// every defender ("attacking that player", a union for "attacking that player or a planeswalker they control"):
        /// nothing joins when none of them can be attacked.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        against: Option<Ref>,
    },
    /// Puts a creature into the attack of the player who controls it now, attacking a player or planeswalker that
    /// player's attacking creatures are attacking, chosen by the effect's controller ("choose a player or planeswalker
    /// that opponent is attacking. ~ is attacking that player or planeswalker", CR 508.4); it was never declared as an
    /// attacker, and with nothing to choose it does not attack.
    R5084JoinTheirAttack {
        /// The creature that joins the attack.
        what: Ref,
    },
    /// Notes the number and kind of counters on the object `what` names under the name, as it is now ("Note the number
    /// and kind of counters that were on that creature"); `Destination::R122BattlefieldNoted` puts them back, also from a
    /// delayed trigger the resolution sets up (CR 603.7c).
    R122NoteCounters {
        /// The object whose counters are noted.
        what: Ref,
        /// The name of the note.
        #[serde(rename = "as")]
        bind: String,
    },
    /// Each player `who` names reveals the top card of their library; the one player who revealed the card with the
    /// greatest mana value is bound to the name, and nobody when two or more tie for it or no card is revealed (a player
    /// with an empty library reveals nothing).
    R115RevealContest {
        /// Who reveals.
        #[serde(
            default = "Ref::each_player",
            skip_serializing_if = "Ref::is_each_player"
        )]
        who: Ref,
        /// The name the winner is bound to.
        #[serde(rename = "as")]
        bind: String,
    },
    /// For each creature `of` names that attacks or attacked (CR 702.116a), its controller may create for every opponent
    /// other than the player it attacks a token copy of it, tapped and attacking that opponent or a planeswalker they
    /// control; the tokens are never declared as attackers (CR 508.4).
    MyriadCopies {
        /// The attacking creatures that are copied.
        of: Ref,
        /// Names the tokens for the effects that follow ("exile the tokens at end of combat").
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Unattaches Auras, Equipment or Fortifications from what they are attached to (CR 701.3d).
    Unattach {
        /// The permanents unattached; one attached to nothing stays as it is.
        what: Ref,
    },
    /// Transforms permanents.
    Transform {
        /// What transforms.
        what: Ref,
    },
    /// Flips flip cards (CR 710): a flip card on the battlefield becomes its bottom half and stays so until it leaves.
    Flip {
        /// What flips.
        what: Ref,
    },
    /// Turns face-down permanents face up (CR 702.37e, 708.8); a permanent that is face up already is passed over.
    TurnFaceUp {
        /// What is turned.
        what: Ref,
    },
    /// The controller of each spell `what` names exiles it, and its card keeps the spell as it was: its modes, targets, X,
    /// optional costs and the way it was cast (CR 707.10), for `R707PutBack` ("Target spell's controller exiles it"). A copy
    /// of a spell ceases to exist instead (CR 707.10a). The cards are bound to `as`, as they are in exile, and the
    /// controllers of the spells to `player_as`.
    R707ExileSpell {
        /// The spells exiled.
        what: Ref,
        /// The name the cards exiled are bound to.
        #[serde(rename = "as")]
        bind: String,
        /// The name the controllers of the spells are bound to.
        player_as: String,
    },
    /// The player puts each card in exile `what` names that an `R707ExileSpell` kept a spell for onto the stack as a copy
    /// of that original spell, with its choices, under their control (CR 707.10): it is not cast, so nothing that
    /// triggers on a cast triggers ("the player puts it onto the stack as a copy of the original spell").
    R707PutBack {
        /// Who puts it onto the stack and controls it.
        who: Ref,
        /// The cards put back.
        what: Ref,
    },
    /// Turns the cards lying face down in exile that `what` names face up, for every player to see (CR 406.3): "Turn all
    /// cards exiled with ~ face up." A card face up already, or in another zone, is passed over. The cards turned are
    /// bound to the name, as they are then.
    R406TurnUpExiled {
        /// What is turned.
        what: Ref,
        /// The name the cards turned are bound to.
        #[serde(rename = "as")]
        bind: String,
    },
    /// Turns face-up permanents face down as 2/2 morphs (CR 708.2a).
    TurnFaceDown {
        /// What is turned.
        what: Ref,
    },
    /// Turns face-up permanents face down as 2/2 Horror creatures (CR 708.2a): "turn ... face down. They're 2/2 Horror
    /// creatures."
    R6701TurnFaceDownHorror {
        /// What is turned.
        what: Ref,
    },
    /// Makes prepare cards on the battlefield prepared: while one is, its controller may cast a copy of its spell face and doing so unprepares it. A permanent that is prepared already, is no prepare card or is not on the battlefield is passed over.
    Prepare {
        /// What becomes prepared.
        what: Ref,
    },
    /// Makes prepared permanents unprepared ("It becomes unprepared."): one that is not prepared is passed over.
    Unprepare {
        /// What becomes unprepared.
        what: Ref,
    },
    /// Suspects creatures on the battlefield (CR 701.60): while one is suspected, it has menace and can't block. One that
    /// is suspected already, is no creature or is not on the battlefield is passed over.
    Suspect {
        /// What becomes suspected.
        what: Ref,
    },
    /// Makes suspected permanents no longer suspected (CR 701.60d).
    Unsuspect {
        /// What stops being suspected.
        what: Ref,
    },
    /// Solves Cases on the battlefield (CR 719.3): a solved Case stays solved until it leaves. One that is solved
    /// already, is no Case or is not on the battlefield is passed over.
    Solve {
        /// What becomes solved.
        what: Ref,
    },
    /// Harnesses permanents: their ∞ abilities work from then on.
    Harness {
        /// What becomes harnessed.
        what: Ref,
    },
    /// Exiles cards face up and makes them plotted (CR 702.170): each one's owner may cast it without paying its mana cost
    /// as a sorcery on a later turn ("Exile target spell. It becomes plotted.").
    Plot {
        /// What becomes plotted.
        what: Ref,
    },
    /// The player surveils (CR 701.25): looks at the top cards of their library and puts any into the graveyard.
    Surveil {
        /// Who surveils.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many cards.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The name the cards put into the graveyard are bound to, as the cards they become ("if you put a nonland card
        /// into your graveyard this way").
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
        /// The name the cards put back on top are bound to ("for each card you put on top of your library").
        #[serde(rename = "kept_as", default, skip_serializing_if = "Option::is_none")]
        kept: Option<String>,
    },
    /// The player proliferates (CR 701.34): chooses permanents and players with counters and gives each another.
    Proliferate {
        /// Who proliferates.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// Name later effects use for the permanents given counters this way.
        #[serde(default, rename = "as", skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Goads creatures (CR 701.15): until the goader's next turn they attack each combat if able and attack a player
    /// other than the goader if able.
    Goad {
        /// The creatures goaded.
        what: Ref,
    },
    /// Ends the goading of creatures ("each creature you control is no longer goaded"): every effect that goaded them
    /// stops for them, whoever goaded them; a permanent that says a creature is goaded goes on saying so.
    EndGoad {
        /// The creatures no longer goaded.
        what: Ref,
    },
    /// A creature fights another (CR 701.14): each deals damage equal to its power to the other.
    Fight {
        /// The creature that fights.
        what: Ref,
        /// The creature it fights.
        with: Ref,
        /// The name the excess damage dealt to the creatures `with` names is kept under, for `Amount::Bound` in the steps
        /// after it ("When excess damage is dealt to the creature an opponent controls this way").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        excess_as: Option<String>,
    },
    /// "Venture into the dungeon" (CR 701.49): the player enters the first room of a dungeon they choose, or moves one
    /// room down along an arrow; "venture into Undercity" (`undercity`) enters only Undercity.
    Venture {
        /// Who ventures.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// Whether it is "venture into Undercity".
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        undercity: bool,
    },
    /// "Open an Attraction" (CR 701.51): the player puts the top card of their Attraction deck onto the battlefield, once
    /// for each of `count`; a player without an Attraction deck opens nothing.
    OpenAttraction {
        /// Who opens.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many Attractions.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// "Assemble a Contraption" (Unstable): the player puts the top card of their Contraption deck onto the battlefield
    /// and assigns it to one of their three sprockets, once for each of `count`; a player without a Contraption deck
    /// assembles nothing.
    P170bAssemble {
        /// Who assembles.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many Contraptions.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// "Put a sticker on a nonland permanent you own" (CR 123): the player chooses an object of `on` they own, a sticker
    /// not yet used on one of their sticker sheets and pays its ticket cost; with no such object or no sticker they can
    /// pay for, nothing happens.
    PutSticker {
        /// Who puts it.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The objects it may go on: permanents, or cards in the zone an `In` names.
        on: Selector,
        /// Only a sticker of this kind ("put a name sticker on it"); any sticker when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<crate::ability::StickerKind>,
        /// Up to this many stickers, one at a time, each on an object of `on` and each optional ("put up to two name
        /// stickers on it", "distribute up to two art stickers among one or two nonland permanents you own"); one
        /// sticker that must be put when 0.
        #[serde(default, skip_serializing_if = "crate::effect::is_zero_u32")]
        up_to: u32,
        /// Only a sticker whose ticket cost is this or less, put on without paying its tickets ("an ability sticker with
        /// ticket cost X or less on it without paying that sticker's ticket cost"); a paid sticker when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        r114_free_at_most: Option<Amount>,
    },
    /// "Choose creatures you control one at a time until each creature you control has been chosen. Each of those
    /// creatures gets +1/+1 until end of turn for each creature chosen before it." (Parade!): the controller orders the
    /// objects of `what`, and the nth chosen gets +(n-1)/+(n-1) until end of turn.
    Parade {
        /// The objects chosen one at a time.
        what: Selector,
    },
    /// "Claim the prize" of the Attraction that is the source: its prize abilities trigger (`TriggerPattern::Prize`), as
    /// do the abilities that wait for a player to claim a prize (`TriggerPattern::ClaimedPrize`).
    ClaimPrize {
        /// Who claims it.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// "Roll to visit your Attractions" (CR 701.52): the player rolls a six-sided die and each Attraction they control
    /// with that number lit up is visited.
    RollToVisit {
        /// Who rolls.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// The player unlocks a locked door of a Room they control, which they choose (CR 709.5): "unlock a locked door of a
    /// Room you control".
    UnlockDoor {
        /// Who unlocks it.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// The controller of the effect locks an unlocked door or unlocks a locked door of the Room `what` names, the door
    /// they choose (CR 709.5): "Lock or unlock a door of target Room you control".
    LockOrUnlockDoor {
        /// The Room.
        what: Ref,
    },
    /// Each player named creates a token that is a copy of one half, which they choose, of a Room card picked at random
    /// among `from` (CR 709.5, 707.2): a Room with that one door, which enters locked. A name the game cannot resolve is
    /// no candidate.
    CleRoomHalf {
        /// Who creates the token and chooses the half.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The names of the Room cards.
        from: Vec<String>,
        /// The name the tokens are bound to.
        #[serde(default, rename = "as", skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// The controller of the effect unlocks a locked door of each Room `what` names, the one they choose when both are
    /// locked (CR 709.5e): "then unlock it".
    CleUnlockDoorOf {
        /// The Rooms.
        what: Ref,
    },
    /// The controller of the effect, or the player `by` names, controls the player during that player's next turn
    /// (CR 722): "You control target player during that player's next turn."
    ControlPlayer {
        /// The player controlled.
        who: Ref,
        /// The player who controls them: the controller of the effect when left out ("The first player controls the
        /// second player during the second player's next turn").
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        by: Ref,
        /// Whether that player takes an extra turn after that turn (Emrakul, the Promised End).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        extra_turn: bool,
        /// The spell or ability while whose resolution the control lasts, in place of the player's next turn ("You
        /// control that player until ~ finishes resolving"); nothing happens when it names none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        while_resolving: Option<Ref>,
        /// While the control lasts the player activates only mana abilities of lands they control ("the player can
        /// activate mana abilities only if they're from lands that player controls").
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        land_mana: bool,
    },
    /// The controller of the effect controls the players during each one's next combat phase (CR 722, 506.1): "You
    /// control target opponent during their next combat phase."
    R6701ControlCombat {
        /// The players controlled.
        who: Ref,
    },
    /// The game restarts (CR 727); `keep` stays exiled, then enters under your control.
    RestartGame {
        /// The exiled cards kept.
        keep: Selector,
    },
    /// Each player the reference names who has a speed above 1 has it reduced by 1 (CR 702.179): "reduce that opponent's
    /// speed by 1. This effect can't reduce their speed below 1."
    ReduceSpeed {
        /// The players slowed.
        who: Ref,
    },
    /// Each player the reference names who has a speed below 4 has it raised by 1 (CR 702.179d): "increase your speed by 1".
    IncreaseSpeed {
        /// The players sped up.
        who: Ref,
    },
    /// The player becomes the monarch (CR 724).
    BecomeMonarch {
        /// Who becomes it.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// The Ring tempts the player (CR 701.54): their Ring level rises (to 4 at most) and they choose a creature they
    /// control as their Ring-bearer, if they control one.
    RingTempts {
        /// Who is tempted.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// The player takes the initiative (CR 725), even when they have it.
    TakeInitiative {
        /// Who takes it.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// "You get an emblem with "..."" (CR 114): each player named gets an emblem in their command zone with these
    /// abilities, written as on a permanent; the emblem's abilities work from the command zone for the rest of the game.
    CreateEmblem {
        /// Who gets one.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// Its abilities.
        abilities: Vec<crate::ability::Ability>,
    },
    /// Until end of turn each player named has these abilities, written as on a permanent ("Until end of turn, any time
    /// you could activate a mana ability, you may pay 1 life. If you do, add {C}."): they are held by an emblem in the
    /// player's command zone that ceases to exist in the cleanup step.
    R6051PlayerGains {
        /// Who gains them.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The abilities.
        abilities: Vec<crate::ability::Ability>,
    },
    /// A Spirit returns to life (`docs/delves.md`, Spirits): each player named who is a Spirit loses its haunt emblem, is a
    /// living player again with this life total and draws this many cards; anyone else is unchanged.
    Revive {
        /// Who returns.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The life total they return with.
        life: Amount,
        /// The cards they draw.
        #[serde(default = "Amount::zero", skip_serializing_if = "Amount::is_zero")]
        draw: Amount,
    },
    /// It becomes day or night (CR 726.3): the designation changes, and nothing happens when it already is that.
    BecomeDayNight {
        /// What it becomes.
        to: DayNight,
    },
    /// Each player named amasses (CR 701.47): counters go on an Army they control, a new 0/0 Army token if they have none.
    Amass {
        /// Who amasses ("Its controller amasses Goblins X").
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The creature type of the Army token ("Amass Orcs 2").
        subtype: Subtype,
        /// How many +1/+1 counters.
        count: Amount,
        /// The name the Army that got the counters is bound to, for the steps after it ("the amassed Army").
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// The controller empowers Jace (Reality Fracture): with no Jace planeswalker token they control, a blue 0-loyalty
    /// Jace planeswalker token with "[-1]: Surveil 1" and "[-3]: Draw a card" is created first; then that many loyalty
    /// counters go on a Jace planeswalker token they control ("Empower Jace 2").
    Empower {
        /// How many loyalty counters.
        count: Amount,
    },
    /// Each player named incubates (CR 701.53): they create an Incubator token with that many +1/+1 counters on it.
    Incubate {
        /// Who incubates.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many +1/+1 counters.
        count: Amount,
    },
    /// The player conjures cards (Alchemy): new cards named `name`, taken from the game's card library, are created in
    /// a zone of theirs. A name the game cannot resolve conjures nothing.
    Conjure {
        /// Who conjures and owns the cards.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The card's name.
        name: String,
        /// The zone the cards are created in: a hand, the top of a library, a graveyard or exile.
        zone: ZoneKind,
        /// How many cards.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// The player seeks cards (Alchemy): random cards from their library that match the filter go to their hand, chosen
    /// with the game's random source; fewer when fewer match.
    Seek {
        /// Who seeks.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// What the cards must be.
        filter: Selector,
        /// How many cards.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// The source creature becomes monstrous (CR 701.37): it gets +1/+1 counters.
    Monstrosity {
        /// How many +1/+1 counters.
        count: Amount,
    },
    /// The source creature becomes renowned (CR 702.112): it gets +1/+1 counters, unless it is renowned already.
    Renown {
        /// How many +1/+1 counters.
        count: Amount,
    },
    /// The source creature exploits (CR 702.110): the player may sacrifice a creature they control, and the source
    /// exploits that creature.
    Exploit {
        /// Who sacrifices.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// The source creature enlists the creatures `what` names (CR 702.154a): each untapped one becomes tapped, and the
    /// source has enlisted it.
    Enlist {
        /// The creatures enlisted.
        what: Ref,
    },
    /// Two creatures become paired (CR 702.95): `what` and the creature `with` names; nothing happens unless both are
    /// unpaired creatures on the battlefield under one controller who is the player that resolves it.
    Pair {
        /// The creature that is paired (the soulbond creature, or the creature that entered).
        what: Ref,
        /// The creature it is paired with.
        with: Ref,
    },
    /// The source Vehicle becomes crewed (CR 702.122) by the creatures tapped to pay the ability, or the source Mount
    /// becomes saddled (CR 702.171) by them when `saddle`: the event cards trigger on; the type change is its own effect.
    Crewed {
        /// The source is a Mount that becomes saddled.
        #[serde(default, skip_serializing_if = "is_false")]
        saddle: bool,
    },
    /// The source Class becomes this level (CR 716.2): its level rises to it; a Class already at that level or above does
    /// nothing.
    BecomeLevel {
        /// The level the Class becomes.
        level: u32,
    },
    /// The source creature adapts (CR 701.46): it gets +1/+1 counters if it has none.
    Adapt {
        /// How many +1/+1 counters.
        count: Amount,
    },
    /// The player bolsters (CR 701.39): puts counters on the creature they control with the least toughness.
    Bolster {
        /// How many +1/+1 counters.
        count: Amount,
        /// The name the chosen creature is bound to for the steps after it ("the chosen creature").
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// The source creature's controller fabricates (CR 702.123): they may put the counters on it, and otherwise create that many Servo tokens; a source that has left the battlefield only makes the tokens.
    Fabricate {
        /// How many +1/+1 counters, or Servo tokens.
        count: Amount,
    },
    /// Creatures explore (CR 701.44): a land on top goes to the hand, any other card gives a counter and may go to the graveyard.
    Explore {
        /// The creatures that explore.
        what: Ref,
    },
    /// Creatures connive (CR 701.50): their controller draws and discards, a nonland discard gives a +1/+1 counter.
    Connive {
        /// The creatures that connive.
        what: Ref,
        /// How many cards each controller draws and then discards ("connives X", CR 701.50e); one when absent.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// The player exiles cards from the top of their library, face up one at a time, until one matches the filter
    /// (CR 702.85a, 701.57a); a library that runs out ends it with nothing found.
    ExileUntil {
        /// Whose library.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// What the card that ends the exiling must be.
        filter: Selector,
        /// The exiling goes on until the cards the player has exiled this way have this total mana value or more, the last
        /// one also matching the filter ("until they have exiled cards with total mana value 5 or greater"); the first
        /// card that matches ends it when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        total: Option<Amount>,
        /// The exiling goes on until this many cards matching the filter are exiled ("until you exile two nonland cards with
        /// mana value 4 or less"), each bound to `as`; one when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        r120_count: Option<Amount>,
        /// The name the card found is bound to.
        #[serde(rename = "as")]
        bind: String,
        /// The name every card exiled, the one found included, is bound to.
        exiled_as: String,
    },
    /// The player reveals cards from the top of their library, one at a time, until `count` of them match the filter (CR
    /// 701.20); a library that runs out ends it with the matches found so far. The revealed cards stay in the library
    /// until a later step moves them.
    RevealUntil {
        /// Whose library.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// What each card that counts must be.
        filter: Selector,
        /// How many matching cards end the revealing.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The revealing also ends once this many cards are revealed, whichever comes first ("until an artifact card or
        /// X cards are revealed"); no such end when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        most: Option<Amount>,
        /// The name the matching cards are bound to.
        #[serde(rename = "as")]
        bind: String,
        /// The name every card revealed, the matching ones included, is bound to.
        revealed_as: String,
    },
    /// The player exiles cards from the top of their library, face up (CR 406.3), or face down for no player to look at
    /// with `sealed`, and binds them.
    ExileTop {
        /// Whose library.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many cards.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The name the cards exiled are bound to, each as the object it becomes in exile.
        #[serde(rename = "as")]
        bind: String,
        /// The cards lie face down and no player may look at them (CR 406.3).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        sealed: bool,
        /// The cards come from the bottom of the library, the bottom card first ("exile that many cards from the bottom
        /// of your library").
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        bottom: bool,
        /// The cards lie face down and only this player, who exiles them, may look at them (CR 406.3): "Target opponent
        /// looks at the top card of your library, then exiles it face down"; never with `sealed`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        r406_held_by: Option<Ref>,
    },
    /// The player may cast a card during the resolution, without waiting for priority (CR 608.2g); `otherwise` is
    /// done when they do not.
    CastFromZone {
        /// Who casts it.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The card cast.
        what: Ref,
        /// It is cast without paying its mana cost (CR 118.9).
        #[serde(default, skip_serializing_if = "is_false")]
        free: bool,
        /// The card is played, not cast: a land is put onto the battlefield as a land play when its player could play one now, other cards are cast (CR 305.1, 702.75a).
        #[serde(default, skip_serializing_if = "is_false")]
        play: bool,
        /// The alternative cost it is cast for (CR 118.9): `Madness` pays the madness cost of the card, `Suspend` pays nothing; the spell remembers it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        way: Option<CastWay>,
        /// What it is cast for rather than its mana cost (CR 118.9): "by paying life equal to its mana value"; an amount in
        /// it counts the card cast as `This`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rather: Option<Cost>,
        /// What its caster pays with it in addition to its other costs (CR 601.2f): "by paying {R}{R} in addition to its
        /// other costs".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        additional: Option<Cost>,
        /// The card is cast transformed: the spell is its back face (CR 712.4, 310.11b "cast it transformed").
        #[serde(default, skip_serializing_if = "is_false")]
        transformed: bool,
        /// Which mana may pay for the spell: "mana of any type can be spent to cast that spell" (CR 609.4b).
        #[serde(default, skip_serializing_if = "SpendAs::is_normal")]
        spend_as: SpendAs,
        /// The most mana value the spell may have, read from the face cast and not from the card (CR 702.85a, 701.57a "if the
        /// resulting spell's mana value is ..."): a back face above it is not offered.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at_most: Option<Amount>,
        /// What the spell is, read from the face cast and not from the card (CR 601.2a, 712.8, 715.3b): "an instant or sorcery
        /// spell with mana value 3 or less" offers the cards with a face that fits, and only that face.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spell: Option<Selector>,
        /// The name the spell cast is bound to, as the object it is on the stack ("that spell"); nothing is bound when the
        /// card is not cast or is played as a land.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
        /// Done when the card is not cast: the player declines, or nothing lets it be cast.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        otherwise: Vec<Effect>,
        /// The card is cast if able, with no question ("Cast the copies if able"): only a card that can't be cast is
        /// left (CR 608.2g).
        #[serde(default, skip_serializing_if = "is_false")]
        must: bool,
    },
    /// The player may cast spells from among the cards `from` names, one at a time in the order they choose, while what
    /// they cast stays within the budget (CR 608.2g): at most `most` spells, and mana values of the spells adding up
    /// to at most `total` ("any number of spells from among cards exiled with this artifact with total mana value X or
    /// less", "up to three of the copies").
    P160CastWithin {
        /// Who casts them.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The cards cast from.
        from: Ref,
        /// The most spells cast; any number when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        most: Option<Amount>,
        /// What each spell is, read from the face cast and not from the card (`CastFromZone`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spell: Option<Selector>,
        /// The most their mana values add up to; any total when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        total: Option<Amount>,
        /// They are cast without paying their mana costs (CR 118.9).
        #[serde(default, skip_serializing_if = "is_false")]
        free: bool,
        /// Names the spells cast for the steps that follow ("If those spells would be put into your graveyard").
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// The player copies a card in exile (CR 707.12) and binds the copy: a token card in exile that its owner may cast
    /// (`CastFromZone`) and that ceases to exist as soon as it is anywhere but on the stack (CR 704.5e).
    CopyCard {
        /// Who owns the copy.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The card copied.
        what: Ref,
        /// The name the copy is bound to, as the object it becomes in exile.
        #[serde(rename = "as")]
        bind: String,
    },
    /// The player creates a copy of the card with the name the resolution chose from outside the game (Garth One-Eye:
    /// "Create a copy of the card with the chosen name") and binds it: a token card in exile, as `CopyCard` makes, taken
    /// from the cards the game can conjure.
    CopyNamedCard {
        /// Who owns the copy.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The name the card's name was chosen under (`ChooseValue` of `ValueKind::OptionsNotNoted`).
        chosen: String,
        /// The name the copy is bound to, as the object it becomes in exile.
        #[serde(rename = "as")]
        bind: String,
    },
    /// The player creates a copy of the card with the name noted on the source (`Destination::R6008FaceDownAs` with
    /// `note_name`: "create a copy of the card with the noted name") and binds it as `CopyCard` binds its copies: a token
    /// card in exile. A source that noted no name, such as a copy of the permanent, makes no copy and binds nothing.
    R6008CopyNoted {
        /// Who owns the copy.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The name the copy is bound to, as the object it becomes in exile.
        #[serde(rename = "as")]
        bind: String,
    },
    /// Logs a keyword action the steps before it performed, so "whenever you investigate" and the like trigger; it changes
    /// nothing else (investigate CR 701.16a, discover 701.57, manifest dread 701.62, gift 702.174).
    Performed {
        /// What was done: `Investigated`, `Discovered`, `ManifestedDread` or `GaveGift`.
        action: crate::did::Action,
        /// Who did it.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many times (an investigation for each Clue token made).
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        times: Amount,
        /// The card it concerns: the card discovered, or the card manifest dread put into the graveyard.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        card: Option<Ref>,
        /// The discover value.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<Amount>,
        /// The player given the gift.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Ref>,
    },
    /// The player puts the cards of their graveyard in any order they choose (CR 404.2): "reorder your graveyard as you
    /// choose".
    R111OrderGraveyard {
        /// Whose graveyard.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// The value of X of each spell named that is still on the stack doubles ("double the value of X", CR 107.3): the
    /// spell and the permanent it becomes read the new X.
    R112DoubleX {
        /// The spells.
        what: Ref,
    },
    /// The value of X of each spell or ability named that is still on the stack becomes `value` ("you may have the value of
    /// X become 5", CR 107.3): the spell, the permanent it becomes and the ability read the new X.
    R123XBecomes {
        /// The spells and abilities.
        what: Ref,
        /// The new value of X.
        value: u32,
    },
    /// The player learns (CR 701.48): they may discard a card, and draw a card if they do; a Lesson from outside the game is not available.
    Learn {
        /// Who learns.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// The player time travels (CR 701.56): each suspended card and permanent with a time counter gains or loses one.
    TimeTravel {
        /// Who time travels.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// The cards in exile `what` names gain suspend (CR 702.62): at each of its owner's upkeeps a time counter is removed,
    /// and when the last is, they may cast it without paying its mana cost; a creature cast so has haste. The suspend lasts
    /// while the card stays in exile.
    GainSuspend {
        /// The exiled cards.
        what: Ref,
        /// Only a card that does not have suspend gains it ("If it doesn't have suspend, it gains suspend.").
        #[serde(default, skip_serializing_if = "is_false")]
        unless_has: bool,
    },
    /// Each player `who` names exiles the top card of their library; the players tied for the greatest mana value among
    /// the cards exiled repeat this among themselves until one alone has it, and that player is bound to the name
    /// (Timesifter). A player who exiles no card drops out; no one is bound when every player still in it does.
    R123ExileContest {
        /// Who takes part.
        #[serde(
            default = "Ref::each_player",
            skip_serializing_if = "Ref::is_each_player"
        )]
        who: Ref,
        /// The name the winner is bound to.
        #[serde(rename = "as")]
        bind: String,
    },
    /// The player takes extra turns after this one (CR 500.7): the latest added is taken first.
    ExtraTurn {
        /// Who takes them.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The untap step of each is skipped ("Skip the untap step of that turn").
        #[serde(default, skip_serializing_if = "is_false")]
        skip_untap: bool,
        /// Power-up abilities can't be activated during each of them ("During that turn, power-up abilities can't be
        /// activated.").
        #[serde(default, skip_serializing_if = "is_false")]
        no_power_up: bool,
        /// Damage can't be prevented then.
        #[serde(default, skip_serializing_if = "is_false")]
        r109_unpreventable: bool,
        /// A delayed triggered ability of each of them, at the beginning of its end step ("At the beginning of that
        /// turn's end step, you lose the game."); none when empty.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        at_end: Vec<Effect>,
    },
    /// The turn ends (CR 723): the other spells and abilities on the stack are exiled, combat ends and the game goes on
    /// at the cleanup step.
    EndTurn,
    /// The combat phase ends (the Mandate of Peace rulings): every spell and ability on the stack is exiled, this one
    /// included, attackers and blockers are removed from combat, and the game goes on at the phase after combat without
    /// the end of combat step. Nothing happens outside a combat phase.
    R117EndCombat,
    /// "Choose a counter on target enchantment you control. Put another counter of that kind on it.": the controller
    /// chooses one kind among the counters on each permanent the reference names (asked only when it has several kinds)
    /// and one more counter of that kind is put on it; a permanent with no counters gets none.
    R117AnotherOfKind {
        /// The permanents.
        on: Ref,
    },
    /// Phases are added after the current phase (CR 500.8), in this order and before any phase added earlier:
    /// "After this main phase, there is an additional combat phase followed by an additional main phase."
    AddPhase {
        /// The phases added.
        phases: Vec<PhaseKind>,
        /// They come "after this main phase": nothing is added outside a main phase, whoever's turn it is.
        #[serde(default, skip_serializing_if = "is_false")]
        ce7_after_main: bool,
        /// They come after the second main phase of the turn, from any phase before its end ("After the second main phase
        /// this turn, there's an additional combat phase followed by an additional main phase"); nothing once it has ended.
        #[serde(default, skip_serializing_if = "is_false")]
        after_second_main: bool,
    },
    /// A step is added right after the current step, before any step added earlier ("you get an additional upkeep step
    /// after this step", "there is an additional end step after this step"); nothing is added before the first turn.
    AddStep {
        /// The step added.
        step: crate::trigger::Step,
        /// How many such steps are added ("you get that many additional upkeep steps").
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The steps come after the current phase, each on its own and not as part of a phase (CR 500.10: "you get that
        /// many additional upkeep steps after this phase"), before any phase added earlier.
        #[serde(default, skip_serializing_if = "is_false")]
        after_phase: bool,
    },
    /// The player wins the game.
    WinGame {
        /// Who wins.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// The player loses the game (CR 104.3).
    LoseGame {
        /// Who loses.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
    },
    /// The game is a draw (CR 104.4): every player still in it leaves it at once.
    DrawGame {},
    /// A player's life total becomes `amount`: the difference is gained or lost as life (CR 119.5).
    SetLife {
        /// Whose life total changes.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The new life total.
        amount: Amount,
    },
    /// Two players exchange life totals (CR 119.7): each gains or loses the difference. Nothing happens when either
    /// player's life total can't change.
    ExchangeLife {
        /// The first player.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The other player.
        with: Ref,
    },
    /// A player's life total and a creature's toughness are exchanged (CR 701.12c): the player gains or loses life to the
    /// creature's toughness, and the creature's toughness becomes the player's former life total (layer 7b, for good).
    /// Nothing happens when the creature is not on the battlefield or the life total can't change.
    ExchangeLifeWithToughness {
        /// The player.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The creature.
        what: Ref,
    },
    /// All damage marked on each creature is removed (CR 120.6).
    RemoveDamage {
        /// The creatures.
        what: Ref,
    },
    /// Does `effects` again and again while `condition` holds, read before each pass (after the first with
    /// `at_least_once`), and at most `most` times.
    RepeatWhile {
        /// What must hold for a pass to begin.
        condition: Condition,
        /// What each pass does; a name bound inside is bound anew in each pass.
        effects: Vec<Effect>,
        /// The most passes, a hard bound ([`MOST_PASSES`] at the highest).
        most: u32,
        /// A second bound, an amount read before each pass ("X times"); no bound but `most` when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        times: Option<Amount>,
        /// The first pass begins without reading `condition`: the body is done at least once (a do-while).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        at_least_once: bool,
        /// The players this names are asked in turn whether a pass begins, once `condition` holds, until one says yes; with
        /// no yes the repeat ends ("You may repeat this process any number of times", "As many times as you choose").
        /// The first pass of an `at_least_once` repeat is not asked.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ask: Option<Ref>,
    },
    /// `who` separates the objects `what` names into two piles (CR 700.3), then `chooser` chooses one pile: that pile is
    /// bound as `chosen_as`, the other as `rest_as`. `Opponents` as the chooser is one opponent the controller picks.
    SeparatePiles {
        /// Who separates the objects.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The objects.
        what: Ref,
        /// How many of the piles are face down: the chooser is told only how many cards one holds. With one, the other
        /// pile is face up to every player.
        #[serde(default, skip_serializing_if = "FaceDownPiles::is_none")]
        face_down: FaceDownPiles,
        /// Who chooses a pile.
        chooser: Ref,
        /// The name of the pile chosen.
        #[serde(rename = "as")]
        chosen_as: String,
        /// The name of the other pile.
        rest_as: String,
    },
    /// Each player `who` names separates the objects of `what` they control (own, off the battlefield) into the piles
    /// `piles` names, in turn order from the controller (CR 700.3); piles can be empty. Each pile is bound under its name
    /// (a label: "a \"left\" pile and a \"right\" pile"). The piles named in `face_down` are face down: a chooser sees only
    /// how many cards they hold. With `pick`, one pile of each separator is chosen, at random or by the player it names,
    /// and the chosen piles are bound to `chosen_as`.
    R112Piles {
        /// Who separates.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The objects.
        what: Ref,
        /// The piles, each bound under its name.
        piles: Vec<String>,
        /// The piles that are face down.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        face_down: Vec<String>,
        /// How a pile of each separator is chosen; no pile is when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pick: Option<R112PilePick>,
        /// The name the chosen piles are bound to.
        #[serde(default, rename = "as", skip_serializing_if = "Option::is_none")]
        chosen_as: Option<String>,
    },
    /// Does `effects` once for each player or object `over` names, in the order it lists them, with `bind` naming the one
    /// the pass is for (CR 608.2c: "for each player", "each opponent ... that player"). The list is fixed when the effect
    /// begins; a name bound inside `effects` is bound anew in each pass.
    RepeatEach {
        /// The players or objects to repeat for.
        over: Ref,
        /// The name of the one the pass is for.
        #[serde(rename = "as")]
        bind: String,
        /// What each pass does.
        effects: Vec<Effect>,
    },
    /// The player rolls a die with `sides` sides (CR 706) and adds `plus`; the first row of `results` that holds the total
    /// is done, none when no row does. The roll comes from the game's random stream and is logged as it happened.
    RollDice {
        /// Who rolls.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many faces the die has.
        sides: u32,
        /// How many dice are rolled ("roll two d4"); several without `choose` add up to one total ("the total of those results").
        #[serde(default = "c11e_one_die", skip_serializing_if = "c11e_is_one_die")]
        dice: u32,
        /// The roller chooses one result ("and choose one result"): `DieResult::Chosen` reads it and `DieResult::Other`
        /// the other; a choice has no table.
        #[serde(default, skip_serializing_if = "is_false")]
        choose: bool,
        /// Added to the number rolled before the rows are read ("roll a d20 and add the number of cards in your hand").
        #[serde(default = "Amount::zero", skip_serializing_if = "Amount::is_zero")]
        plus: Amount,
        /// One die for each of this many ("roll a d20 for each player being attacked and ignore all but the highest
        /// roll"): every die is rolled and only the highest counts; none is rolled when the amount is 0.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        highest: Option<Box<Amount>>,
        /// What the total does.
        results: Vec<DieRow>,
        /// The number of dice, worked out as the roll happens ("roll X six-sided dice"): each die is kept and the effects
        /// after it read them as `DieResult::Odd`, `Even`, `Total` and `Times`; with no `dice`, choice, `plus` or table.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        count: Option<Amount>,
    },
    /// The player flips a coin (CR 705): `win` is done when they win the flip, `lose` when they lose it. The call carries no
    /// choice, so a flip is won with even odds. The flip comes from the game's random stream and is logged as it happened.
    FlipCoin {
        /// Who flips.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// Done when the flip is won.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        win: Vec<Effect>,
        /// Done when the flip is lost.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        lose: Vec<Effect>,
        /// The card states `lose` before `win` ("If you lose the flip, S. If you win the flip, S."); the flip is the same.
        #[serde(default, skip_serializing_if = "is_false")]
        lose_first: bool,
        /// Flips again after each won flip, `win` done after each, until a flip is lost ("flip a coin until you lose a flip").
        #[serde(default, skip_serializing_if = "is_false")]
        until: bool,
        /// The name the number of flips won is kept under, as a `Let` keeps a number (`Amount::Bound`): "for each flip
        /// you won".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        won_as: Option<String>,
        /// Nobody calls the coin: `win` is done when it comes up heads, `lose` when tails ("the number of coins that came
        /// up heads").
        #[serde(default, skip_serializing_if = "is_false")]
        heads: bool,
        /// How many coins are flipped, all of them before any effect of a result ("Flip that many coins. For each flip you
        /// win, draw a card"): `won_as` keeps the number won for the steps after, with no `win`, `lose` or `until`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        count: Option<Amount>,
    },
    /// The player clashes with an opponent they choose (CR 701.23): each reveals the top card of their library and puts it
    /// on the top or the bottom; `win` is done when the player's card had the greater mana value, `lose` otherwise. Both
    /// lists bind the opponent as [`W9B_CLASHED`] ("that player").
    Clash {
        /// Who clashes.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// Done when the clash is won.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        win: Vec<Effect>,
        /// Done when the clash is not won.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        lose: Vec<Effect>,
        /// Clashes again after each won clash, `win` done before each ("If you win, repeat this process").
        #[serde(default, skip_serializing_if = "is_false")]
        until: bool,
        /// The opponent clashed with ("clash with defending player"); an opponent the clashing player chooses when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        with: Option<Ref>,
    },
    /// Each player votes (CR 701.38), the controller first and the others in turn order. A vote on named choices binds
    /// each name to the players who voted for it; a vote on players or objects binds `bind` to those with the most votes,
    /// all of them when tied, and `tally` to every vote cast. A secret vote is shown to the other seats only when every
    /// vote is cast; a vote on objects is never secret.
    Vote {
        /// What is voted for.
        options: VoteFor,
        /// The votes are cast face down and revealed together ("secretly votes for").
        #[serde(default, skip_serializing_if = "is_false")]
        secret: bool,
        /// Names the players or objects with the most votes when `options` is `Of`.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
        /// Names every vote cast on players or objects, each voted for once for each vote it got ("for each vote they
        /// received").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tally: Option<String>,
        /// Every ballot on players or objects may be left blank ("each player secretly votes for up to one creature", CR
        /// 701.38): a player who leaves it blank casts no vote.
        #[serde(default, skip_serializing_if = "is_false")]
        up_to: bool,
    },
    /// Each player `who` names chooses one of the words, in turn order from the active player (CR 101.4); secret
    /// choices are made face down and revealed together ("each opponent secretly chooses silence or snitch"). Each word
    /// is bound to the players who chose it. No vote: nothing that counts votes sees it.
    ChooseWords {
        /// Who chooses.
        #[serde(
            default = "Ref::each_player",
            skip_serializing_if = "Ref::is_each_player"
        )]
        who: Ref,
        /// The words, each a name of its own.
        words: Vec<String>,
        /// The choices are made face down and revealed together.
        #[serde(default, skip_serializing_if = "is_false")]
        secret: bool,
        /// With players here, the one player `who` names chooses one word for each of them in turn order from the
        /// controller, and each word is bound to the players it was chosen for ("For each player, choose friend or
        /// foe").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        about: Option<Ref>,
    },
    /// Each player `who` names chooses one of the objects face down, in turn order from the active player, and the choices
    /// are revealed together once all are made ("you and target opponent each secretly choose a creature that player
    /// controls. Then those choices are revealed", CR 101.4). A player with nothing to choose from chooses nothing.
    ChooseObjectsSecretly {
        /// Who chooses.
        #[serde(
            default = "Ref::each_player",
            skip_serializing_if = "Ref::is_each_player"
        )]
        who: Ref,
        /// The objects chosen from; `Ref::Chooser` in it is the player who chooses.
        from: Ref,
        /// The name the chosen objects are bound to, each once.
        #[serde(rename = "as")]
        bind: String,
    },
    /// Each player `who` names chooses a whole number from `min` up, the controller first and the others in turn order;
    /// secret numbers are chosen face down and revealed together ("each player secretly chooses a number 0 or greater").
    /// The highest number is remembered under `bind` (`Amount::ChosenAs`), the players who chose it are bound to
    /// `highest` and those who chose the lowest to `lowest`.
    ChooseNumbers {
        /// Who chooses.
        #[serde(
            default = "Ref::each_player",
            skip_serializing_if = "Ref::is_each_player"
        )]
        who: Ref,
        /// The least number allowed.
        #[serde(default = "Amount::zero", skip_serializing_if = "Amount::is_zero")]
        min: Amount,
        /// The numbers are chosen face down and revealed together.
        #[serde(default, skip_serializing_if = "is_false")]
        secret: bool,
        /// The greatest number allowed ("secretly choose 1, 2, or 3"); no greatest when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<Amount>,
        /// The name the highest number is remembered under.
        #[serde(rename = "as")]
        bind: String,
        /// The name the players who chose the highest number are bound to.
        highest: String,
        /// The name the players who chose the lowest number are bound to.
        lowest: String,
    },
    /// The controller secretly chooses a number from `min` to `max` that this source has not chosen before (the source
    /// remembers each number it chose in the slot `as`), a player `guesser` names guesses a number in the same range, and
    /// the number is revealed (CR 706-style secret choice): the number is remembered under `as` and the guess under
    /// `guess_as` (`Amount::ChosenAs`), the guesser is bound to `guesser_as`. With every number chosen before nothing is
    /// chosen, nothing is bound and a following "if you do" fails ("secretly choose a number between 1 and 5 that hasn't
    /// been chosen. If you do, an opponent guesses which number you chose").
    R112GuessNumber {
        /// The least number.
        min: u32,
        /// The greatest number.
        max: u32,
        /// Who guesses; the controller chooses one when it names several.
        guesser: Ref,
        /// The name the number is remembered under, and the slot of the source's memory that holds the numbers it chose.
        #[serde(rename = "as")]
        bind: String,
        /// The name the guess is remembered under.
        guess_as: String,
        /// The name the guesser is bound to.
        guesser_as: String,
    },
    /// The source rolls `dice` dice with `sides` sides (CR 706) and stores the results on itself: its memory slot `slot`
    /// holds them in place of what it held ("roll five six-sided dice and store those results on it");
    /// `Amount::Remembered` and `Amount::R112MostAlike` read them.
    R112RollStore {
        /// How many faces each die has.
        sides: u32,
        /// How many dice.
        dice: u32,
        /// The memory slot of the source.
        slot: String,
    },
    /// The controller may reroll any number of the results stored on the source in `slot` (`R112RollStore`), each asked
    /// in turn; each rerolled die is rolled again with `sides` sides and its new result replaces the old one (CR 706.6).
    R112RerollStored {
        /// How many faces each die has.
        sides: u32,
        /// The memory slot of the source.
        slot: String,
    },
    /// The source stores the number on itself: its memory slot `slot` holds it in place of what it held, for as long as
    /// the source stays, and the permanent a card becomes as it enters keeps it ("pay any amount of life" as it enters,
    /// read by "equal to the life paid as it entered", CR 614.12); `Amount::R113Stored` reads it.
    R114StoreValue {
        /// The number stored.
        value: Amount,
        /// The memory slot of the source.
        slot: String,
    },
    /// The players `who` names bid life: the controller opens with a bid (`start`, or any number from 0), then in turn
    /// order each other player may top the high bid, and the bidding ends when the high bid stands. The high bid is
    /// remembered under `bind` (`Amount::ChosenAs`) and the high bidder is bound to `winner`; bidding loses no life by
    /// itself.
    BidLife {
        /// Who may bid.
        #[serde(
            default = "Ref::each_player",
            skip_serializing_if = "Ref::is_each_player"
        )]
        who: Ref,
        /// The controller's opening bid ("a bid of 0"); any number they choose when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<Amount>,
        /// The name the high bid is remembered under.
        #[serde(rename = "as")]
        bind: String,
        /// The name the high bidder is bound to.
        winner: String,
    },
    /// The player faces a villainous choice (CR 701.56): they choose one of the two lists and it is done.
    VillainousChoice {
        /// The one player who chooses.
        who: Ref,
        /// The first option, as printed.
        first: Vec<Effect>,
        /// The second option, after ", or".
        second: Vec<Effect>,
        /// The options call the player "they" rather than "that player"; nothing changes in play.
        #[serde(default, skip_serializing_if = "is_false")]
        they: bool,
    },
    /// The controller chooses one of the two lists as the effect resolves and only that one is done ("return an
    /// enchantment card from your graveyard to your hand or unlock a locked door of a Room you control"); a choice made
    /// as the ability is put on the stack is a `Modal`.
    Either {
        /// The first option, as printed.
        first: Vec<Effect>,
        /// The second option, after "or".
        second: Vec<Effect>,
    },
    /// `who` chooses one of the lists as the effect resolves and only that one is done ("choose one of three ways"); one
    /// opponent the controller picks for `Opponents`, else the first player named who is still in the game; the controller
    /// by default. The
    /// choice is public, and an unanswered question takes the first option.
    OneOf {
        /// Who chooses.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The options, as printed; two to [`MOST_OPTIONS`].
        options: Vec<Vec<Effect>>,
    },
    /// A step of a Planechase game (CR 901): the controller planeswalks, or chaos ensues. A game without a planar deck,
    /// which every game the engine plays is, does nothing for it.
    Planechase {
        /// What happens.
        act: PlanarAct,
    },
    /// Creates an Aura or Equipment token attached to a permanent, else a player ("create a Wicked Role token attached to
    /// it", CR 303.7, 111.1): the first `to` names on the battlefield or in the game. An Aura token with no such host, or
    /// one it could not enchant, is not created (CR 303.4i); an Equipment token enters unattached then (CR 301.5).
    R6602CreateAttached {
        /// Who controls the token.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// What the token is.
        token: TokenRef,
        /// The permanent or player it enters attached to.
        to: Ref,
        /// Names the token for the steps that follow ("Sacrifice all tokens created this way").
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Creates tokens.
    CreateToken {
        /// Who controls them.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// What they are.
        token: TokenRef,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// They enter tapped.
        #[serde(default, skip_serializing_if = "is_false")]
        tapped: bool,
        /// They enter attacking.
        #[serde(default, skip_serializing_if = "is_false")]
        attacking: bool,
        /// What they attack when the effect names it (CR 508.4a): the first player, planeswalker or battle this names;
        /// one that can no longer be attacked leaves them attacking nothing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        against: Option<Ref>,
        /// They enter blocking the attacking creature this names ("that's blocking that creature"): never declared as
        /// blockers, so nothing triggers on their block.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blocking: Option<Ref>,
        /// Names the tokens for the effects that follow ("then attach this to it").
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// Copies spells on the stack (CR 707.10): each copy is put on the stack above the spell, not cast, with the modes, X,
    /// costs paid and targets of the original. Its controller may choose new targets for it when `new_targets` is set.
    CopySpell {
        /// The spells copied.
        what: Ref,
        /// Who controls the copies and chooses their new targets: the controller of the effect unless it names a player.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many copies of each.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The controller of the copy may choose new targets for it ("You may choose new targets for the copy").
        #[serde(default, skip_serializing_if = "is_false")]
        new_targets: bool,
        /// Changes the copy has ("except that the copy is red").
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        except: Vec<Modification>,
        /// In place of `count`, one copy of a spell with a single target for each other object this selects that the spell
        /// could target, each copy targeting a different one ("copy that spell for each other Golem that spell could
        /// target").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        each_target: Option<Selector>,
        /// With `each_target`, each other player the spell could target gets a copy too ("for each other permanent or
        /// player the spell could target").
        #[serde(default, skip_serializing_if = "is_false")]
        each_player: bool,
    },
    /// Copies activated and triggered abilities on the stack (CR 707.10): each copy is put on the stack above the ability,
    /// not activated and not triggered, with the choices of the original.
    CopyAbility {
        /// The abilities copied.
        what: Ref,
        /// How many copies of each.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The controller of the copy may choose new targets for it.
        #[serde(default, skip_serializing_if = "is_false")]
        new_targets: bool,
        /// In place of `count`, one copy of an ability whose targets are all one object for each other object this
        /// selects that the ability could target, each copy targeting a different one ("copy that ability for each other
        /// creature you control that ability could target").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        each_target: Option<Selector>,
        /// With `each_target`, each other player the ability could target gets a copy too ("for each other permanent or
        /// player the ability could target").
        #[serde(default, skip_serializing_if = "is_false")]
        each_player: bool,
    },
    /// Changes the targets of spells and abilities on the stack (CR 115.7); the controller of the effect chooses the new
    /// ones, each judged as a target of the spell or ability for its own controller.
    ChangeTargets {
        /// The spells and abilities whose targets change.
        what: Ref,
        /// How they change.
        to: NewTargets,
        /// The object a target changes to (`One` only).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        onto: Option<Ref>,
        /// The player who chooses the new targets, in place of the effect's controller ("The player who reveals the card
        /// with the greatest mana value may change the target or targets"); nothing changes when it names nobody.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        r115_who: Option<Ref>,
    },
    /// "You may exchange this permanent with an Aura card in your hand" (aura swap, CR 702.65): the controller may pick
    /// an Aura card in their hand that could enchant what the source is attached to; the source goes to its owner's hand
    /// and the card enters attached to that object or player. When either can't move, neither does (CR 701.12a).
    AuraSwap,
    /// "Redistribute any number of players' life totals": the controller gives each player one of the life totals the
    /// players have as it begins, each total once and never split; each player gains or loses the difference (CR
    /// 119.5), and a player given their own total is one left out.
    R6501RedistributeLife,
    /// "If you both own and control ~ and a creature named N, exile them, then meld them into M" (CR 701.42): when the
    /// controller owns and controls the source and a permanent `with` names, both are exiled, and if both are then cards
    /// of a meld pair in exile they return as one melded permanent with the characteristics of the card `into`.
    Meld {
        /// The partner: the permanent of the pair other than the source (a type and a name).
        with: Selector,
        /// The name of the melded card.
        into: String,
        /// "It enters tapped and attacking": what its controller chooses among the defenders of their attack (CR 508.4).
        #[serde(
            rename = "attacking",
            default,
            skip_serializing_if = "std::ops::Not::not"
        )]
        cle_attacking: bool,
    },
    /// The permanents become copies of an object for a while ("becomes a copy of target creature until end of turn",
    /// CR 707.2): the copy effect is the first layer, and the permanent is what it was again when it ends.
    BecomeCopy {
        /// The permanents that become copies.
        what: Ref,
        /// The object copied.
        of: Ref,
        /// Changes the copy has.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        except: Vec<Modification>,
        /// How long the copy lasts.
        duration: Duration,
    },
    /// Creates a continuous effect from this resolution; the objects are fixed now (CR 611.2c).
    Continuous {
        /// The objects changed.
        affected: Ref,
        /// The changes.
        mods: Vec<Modification>,
        /// How long they last.
        duration: Duration,
    },
    /// Exchanges the controllers of two permanents, or of a permanent and a spell (CR 701.12b): the references together
    /// name exactly two, or nothing happens, as also when one player controls both.
    ExchangeControl {
        /// The two permanents: one reference of two targets, or one reference for each.
        what: Vec<Ref>,
        /// How long the exchange lasts.
        duration: Duration,
    },
    /// Each player gains control of permanents the next player still in the game on a side of them controls (CR 101.4,
    /// 108.4): "each player gains control of all nonland permanents other than ~ controlled by the next player in the
    /// chosen direction", "a nonland permanent of your choice controlled by the player to their right", "each player
    /// chooses a creature controlled by the next player in that direction". Every change is made at once and lasts
    /// for good; a player with nobody else left takes nothing.
    R6401PassControl {
        /// The side; none for the word ("left" or "right") the controller chose in the `ChooseWords` before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        side: Option<crate::refs::Side>,
        /// What passes, judged on each permanent of the giving player.
        what: Selector,
        /// Which of them pass.
        pick: R6401Pick,
    },
    /// For each permanent the reference names the controller chooses a different opponent, and each opponent gains
    /// control of the permanent chosen for them, for good (CR 108.4, 613.1b): "For each of those permanents, choose a
    /// different opponent. Each opponent gains control of the permanent for which they were chosen." Permanents beyond
    /// the number of opponents stay where they are.
    R1084ToDifferentOpponents {
        /// The permanents given away.
        what: Ref,
    },
    /// The controller distributes counters among any number of the permanents the reference names as the effect resolves,
    /// at least one on each chosen ("distribute three stun counters among any number of tapped creatures your opponents
    /// control"); none when it names none.
    R6702Distribute {
        /// The permanents the counters may go on.
        among: crate::refs::Ref,
        /// The kind of counter.
        counter: CounterKind,
        /// How many.
        count: Amount,
    },
    /// A source deals an amount of damage divided among any number of a group as the effect resolves, at least 1 to each one
    /// chosen, all at once ("That creature deals damage equal to its power divided as its controller chooses among any number
    /// of those Wolves"); a division among targets is `Share` instead.
    DivideDamage {
        /// Who chooses and divides.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The source of the damage; the ability's source when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<Ref>,
        /// The permanents the damage may be dealt to.
        among: Ref,
        /// How much.
        amount: Amount,
    },
    /// Each object a vote's tally names gets one counter of the kind for each vote it received, all at once ("For each
    /// creature with one or more votes, put that many stun counters on it").
    R6702CountersPerVote {
        /// The name the vote bound every vote to (`Vote.tally`).
        tally: String,
        /// The kind of counter.
        counter: CounterKind,
    },
    /// A combat phase is added after the first combat phase of the turn (CR 500.8, 505.1a: "After the first combat phase
    /// this turn, there's an additional combat phase"); nothing once that phase has ended. A delayed trigger set up after
    /// it names the added phase as `R110ThatCombatBegins(0)`.
    R110AddCombatAfterFirst,
    /// For each counter of the kind put on an object by the steps before it, one is removed from that object ("For each
    /// +1/+1 counter you put on a creature this way, remove a +1/+1 counter from that creature"); in a delayed trigger it
    /// reads the counters the resolution that set the trigger up put (CR 603.7c), each object as the very object it was.
    R110RemovePutThisWay {
        /// The kind of counter.
        counter: CounterKind,
    },
    /// One counter of each kind the object `to` names lacks is moved onto it from the object `from` names (CR 122.5:
    /// "Move a counter of each kind not on ~ from another target permanent you control onto ~").
    R110MoveEachKindMissing {
        /// The object they leave.
        from: crate::refs::Ref,
        /// The object they go onto.
        to: crate::refs::Ref,
    },
    /// The controller moves one or more counters of any kinds from the object `from` names onto the object `to` names,
    /// one at a time, at least one when there is one (CR 122.5: "Move one or more counters from ~ onto another target
    /// permanent you control"); a following `If Performed` reads whether any moved.
    R110MoveOneOrMore {
        /// The object they leave.
        from: crate::refs::Ref,
        /// The object they go onto.
        to: crate::refs::Ref,
    },
    /// The controller secretly chooses a value the source keeps (CR 706): an opponent, or one of the creature types
    /// listed ("secretly choose an opponent", "secretly choose Human, Merfolk, or Goblin"). The other players learn it
    /// when `CostItem::R110RevealChosen` is paid; `Ref::Chosen` and `Pred::ChosenSubtype` read it.
    R110ChooseSecretly(R110Secret),
    /// The source keeps the value the resolution chose under this name as its own choice, public, for its later abilities
    /// ("II — Choose a card name." of a Saga whose chapter III reads "the chosen name"); nothing once it has left.
    R111KeepChosen(String),
    /// The source notes the type and amount of the mana spent to pay this activation cost, in place of what it noted
    /// before ("Note the type of mana spent to pay this activation cost"); `Produce::R112Noted` reads it.
    R112NoteManaSpent,
    /// The source notes the word or card name the resolution chose under this name ("Note a creature type that hasn't been noted for
    /// this Saga"): the notes stay with the permanent until it leaves (`ValueKind::R112CreatureTypeNotNoted` reads them).
    R112NoteChosen(String),
    /// Changes a rule of the game for a while.
    Rule {
        /// The rule.
        rule: GameRule,
        /// How long.
        duration: Duration,
    },
    /// Creates a shield (CR 615): a replacement effect for a while, whose references name what they do now
    /// (CR 611.2c). A damage shield prevents damage ("prevent the next 3 damage that would be dealt to target creature
    /// this turn").
    Shield {
        /// The event it replaces.
        when: ReplaceWhen,
        /// What happens instead.
        by: ReplaceBy,
        /// How long it lasts.
        duration: Duration,
    },
    /// Creates a delayed triggered ability (CR 603.7); bound names are captured as they are now.
    DelayedTrigger {
        /// The event it waits for.
        when: TriggerPattern,
        /// It triggers once and is gone (the usual case).
        #[serde(default = "yes", skip_serializing_if = "is_true")]
        once: bool,
        /// It waits only until the end of the turn it was set up in ("when you next cast a spell this turn").
        #[serde(default, skip_serializing_if = "is_false")]
        this_turn: bool,
        /// Its event counts only in a later turn than the one it was set up in ("the next turn's upkeep").
        #[serde(default, skip_serializing_if = "is_false")]
        later_turn: bool,
        /// It waits until this runs out instead ("until your next turn, whenever ..."), also when it triggers once.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until: Option<Duration>,
        /// Targets of its own, chosen each time it goes on the stack ("whenever you cast a spell this turn, put a
        /// +1/+1 counter on target creature you control"); `Target(i)` in its effects names them. Without any, its
        /// effects name the targets of the ability that set it up.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        targets: Vec<TargetSpec>,
        /// What it does.
        effects: Vec<Effect>,
        /// An intervening "if" ("when you lose control of that Equipment this turn, if it's attached to a creature you
        /// control, ..."; CR 603.4): checked as it would trigger and as it resolves.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        intervening_if: Option<Condition>,
        /// A price that calls it off, paid at any time before its event ("unless they pay {2} before that step").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unless_paid: Option<UnlessPaid>,
    },
    /// A reflexive triggered ability ("when you do", CR 603.12): when the step before it was carried out, a trigger with
    /// its own `targets` goes on the stack the next time a player would receive priority and runs `effects`; with no
    /// legal target it is removed.
    Reflexive {
        /// The targets, chosen as the trigger goes on the stack.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        targets: Vec<TargetSpec>,
        /// What it does.
        effects: Vec<Effect>,
        /// An intervening "if" ("When you do, if you control a red permanent other than ~, ..."; CR 603.4): the trigger
        /// triggers only when it holds after the step, and does nothing when it no longer holds as it resolves.
        #[serde(default, rename = "if", skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
    },
    /// Does `then` if the condition holds, `otherwise` if not.
    If {
        /// The test.
        condition: Condition,
        /// Done when true.
        then: Vec<Effect>,
        /// Done when false.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        otherwise: Vec<Effect>,
    },
    /// Does `effects` in order as one batch: what they move and damage is judged together by the triggers that read a batch
    /// ("whenever one or more", CR 603.2c, 603.10a), after the last of them.
    Together {
        /// What the batch does.
        effects: Vec<Effect>,
    },
    /// The player may do these effects.
    May {
        /// Who decides; several players are asked in turn order until one says yes.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// What they may do.
        effects: Vec<Effect>,
        /// Names the player who said yes ("Any opponent may ... If a player does, ~ deals damage to that player"); nobody
        /// when none did.
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// The player may pay; `paid` follows if they do, `unpaid` if they do not ("unless pays").
    Pay {
        /// Who may pay.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The cost.
        cost: Cost,
        /// How many times the cost is paid at once ("for each age counter"); nothing is asked when it is 0.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        times: Amount,
        /// Done when the cost is paid.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        paid: Vec<Effect>,
        /// Done when it is not.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        unpaid: Vec<Effect>,
    },
    /// The player may pay the cost any number of times: they choose how many, from none to the most they can pay, and
    /// pay it that many times at once ("you may pay {1}{G} any number of times"). A `Reflexive` right after it ("When you
    /// pay this cost one or more times") triggers only when it was paid, with the number of payments as its
    /// `Amount::Triggering` ("that many").
    PayAnyTimes {
        /// Who may pay.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The cost of one payment.
        cost: Cost,
        /// The most times it may be paid ("up to three times"); as often as they can when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        most: Option<u32>,
        /// The name the number of payments is also kept under, which `Amount::Bound` reads in the steps after it ("X is
        /// the amount of mana that player paid this way").
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        bind: Option<String>,
    },
    /// The ability resolves even when every target it chose became illegal, so CR 608.2b does not stop it ("This ability
    /// still resolves if its target becomes illegal."); as a step it does nothing.
    StillResolves,
    /// Simultaneously, every phased-out creature phases in and every creature with phasing phases out ("Simultaneously,
    /// all phased-out creatures phase in and all creatures with phasing phase out.", CR 702.26): both sets are judged
    /// before either moves, and what is attached goes with each.
    Rephase,
    /// For each attacking creature `what` names, the controller may choose again what it attacks, among the players,
    /// planeswalkers and battles its controller could attack ("you may reselect which player or permanent target
    /// attacking creature is attacking"); it stays an attacking creature that was declared (CR 506.4 does not apply).
    Reattack {
        /// The attacking creatures.
        what: Ref,
        /// Only players are offered ("reselect which player ~ is attacking").
        #[serde(default, skip_serializing_if = "is_false")]
        players: bool,
        /// Now attacking this player.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        r109_to: Option<Ref>,
    },
    /// Binds the players or objects `what` names now under the name, so the steps after it (and a delayed trigger this
    /// resolution sets up) read the same ones however the game changes ("its controller" of a spell about to be countered).
    Bind {
        /// What is named.
        what: Ref,
        /// The name they are kept under.
        #[serde(rename = "as")]
        bind: String,
        /// Adds them to what the name holds, and a repeat around the step keeps the name across its passes: "for each
        /// player, choose a card in their graveyard; put those cards onto the battlefield" names every pick.
        #[serde(default, skip_serializing_if = "is_false")]
        adds: bool,
    },
    /// Fixes the amount as it is when this step runs and keeps it under the name, so `Amount::Bound` reads the same number
    /// in the steps after it however the game changes ("X is the number of cards in your hand", "that many").
    Let {
        /// The name the number is kept under.
        #[serde(rename = "as")]
        bind: String,
        /// The amount worked out when the step runs.
        amount: Amount,
    },
    /// The controller chooses modes when the spell or ability is put on the stack (CR 700.2).
    Modal {
        /// Who chooses the modes when it is not the controller ("an opponent chooses one"). Several players: the first of
        /// them in turn order from the controller who is still in the game. None in the game: the controller chooses.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// How many modes are chosen.
        #[serde(default, skip_serializing_if = "Bounds::is_one")]
        choose: Bounds,
        /// The same mode may be chosen more than once.
        #[serde(default, skip_serializing_if = "is_false")]
        repeat: bool,
        /// The game picks the modes with its random source instead of the controller ('choose one at random'): the
        /// pick is public. Needs a fixed number of modes and no repeats.
        #[serde(default, skip_serializing_if = "is_false")]
        at_random: bool,
        /// Each mode must target a different player ("Each mode must target a different player."): a player that a
        /// mode chosen earlier targets is not offered to the later ones.
        #[serde(default, skip_serializing_if = "is_false")]
        different_players: bool,
        /// None or the most are chosen and no number between ("you may choose two"): the fewest of `choose` is 0.
        #[serde(default, skip_serializing_if = "is_false")]
        none_or_most: bool,
        /// A mode this ability chose earlier in the turn is not offered ('choose one that hasn't been chosen this
        /// turn'); a spell has no earlier choice to keep.
        #[serde(default, skip_serializing_if = "is_false")]
        once_each_turn: bool,
        /// A mode this ability chose earlier, in any turn, is not offered ('choose one that hasn't been chosen'); the
        /// object a permanent becomes after a zone change has chosen nothing.
        #[serde(default, skip_serializing_if = "is_false")]
        once_ever: bool,
        /// Every mode may be chosen instead when this holds as the ability is announced ("If you control a commander as
        /// you cast this spell, you may choose both instead"); the fewest to choose stays.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        all_if: Option<Condition>,
        /// The cost each mode adds to the total cost when chosen, parallel to `modes` (Spree, Tiered); empty when no mode
        /// has one. A mode without a cost holds an empty cost.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        mode_costs: Vec<Cost>,
        /// The cost added for each mode chosen beyond the first (Escalate).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        extra_mode_cost: Option<Cost>,
        /// The pawprints ({P}) each mode takes, parallel to `modes` ("Choose up to five {P} worth of modes"): the modes
        /// chosen take at most the most of `choose` in all; empty when each mode counts one.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pawprints: Vec<u32>,
        /// The modes, in printed order.
        modes: Vec<Mode>,
    },
}

/// How many of the two piles of `Effect::SeparatePiles` are face down.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FaceDownPiles {
    /// Both piles are face up.
    #[default]
    None,
    /// One pile is face down and one face up.
    One,
    /// Both piles are face down.
    Both,
}

impl FaceDownPiles {
    /// Whether no pile is face down.
    #[must_use]
    pub const fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

/// How `Effect::R112Piles` chooses a pile of each separator.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum R112PilePick {
    /// One pile chosen at random ("chooses one of their piles at random").
    Random,
    /// The first player the reference names chooses ("Defending player chooses one of those piles").
    By(Ref),
}

/// The name the card found by exiling until a card matches is bound to.
pub const FOUND: &str = "found";

/// The name every card exiled that way is bound to, the card found included.
pub const EXILED: &str = "exiled";

/// The name every card revealed until a card matches is bound to, the cards found included.
pub const REVEALED: &str = "revealed";

/// The lists of effects inside an effect, in branch order: the rows of a die, the win and loss of a coin or clash, the
/// two options of a choice, each option of a `OneOf`, the `then` and `otherwise` of an `If`, the body of a batch, a
/// `May` or a repeat, the `paid` and `unpaid` of a `Pay`, the `otherwise` of a cast from a zone, and every mode of a
/// `Modal` in card order (a resolution enters a `Modal` by the modes chosen instead).
pub fn branches(effect: &Effect) -> Vec<&[Effect]> {
    match effect {
        Effect::RollDice { results, .. } => {
            results.iter().map(|row| row.effects.as_slice()).collect()
        }
        Effect::FlipCoin { win, lose, .. } | Effect::Clash { win, lose, .. } => vec![win, lose],
        Effect::VillainousChoice { first, second, .. } | Effect::Either { first, second } => {
            vec![first, second]
        }
        Effect::OneOf { options, .. } => options.iter().map(Vec::as_slice).collect(),
        Effect::If {
            then, otherwise, ..
        } => vec![then, otherwise],
        Effect::Together { effects }
        | Effect::May { effects, .. }
        | Effect::RepeatEach { effects, .. }
        | Effect::RepeatWhile { effects, .. } => vec![effects],
        Effect::Pay { paid, unpaid, .. } => vec![paid, unpaid],
        Effect::CastFromZone { otherwise, .. } => vec![otherwise],
        Effect::Modal { modes, .. } => modes.iter().map(|mode| mode.effects.as_slice()).collect(),
        _ => Vec::new(),
    }
}

/// The list of effects of `branch` of an effect to change, counted as [`branches`] counts them.
pub fn branch_mut(effect: &mut Effect, branch: usize) -> Option<&mut Vec<Effect>> {
    match (effect, branch) {
        (Effect::RollDice { results, .. }, _) => {
            results.get_mut(branch).map(|row| &mut row.effects)
        }
        (Effect::FlipCoin { win, .. } | Effect::Clash { win, .. }, 0) => Some(win),
        (Effect::FlipCoin { lose, .. } | Effect::Clash { lose, .. }, 1) => Some(lose),
        (Effect::VillainousChoice { first, .. } | Effect::Either { first, .. }, 0) => Some(first),
        (Effect::VillainousChoice { second, .. } | Effect::Either { second, .. }, 1) => {
            Some(second)
        }
        (Effect::OneOf { options, .. }, _) => options.get_mut(branch),
        (Effect::If { then, .. }, 0) => Some(then),
        (Effect::If { otherwise, .. }, 1) | (Effect::CastFromZone { otherwise, .. }, 0) => {
            Some(otherwise)
        }
        (
            Effect::Together { effects }
            | Effect::May { effects, .. }
            | Effect::RepeatEach { effects, .. }
            | Effect::RepeatWhile { effects, .. },
            0,
        ) => Some(effects),
        (Effect::Pay { paid, .. }, 0) => Some(paid),
        (Effect::Pay { unpaid, .. }, 1) => Some(unpaid),
        (Effect::Modal { modes, .. }, _) => modes.get_mut(branch).map(|mode| &mut mode.effects),
        _ => None,
    }
}

/// The names the effects bind, those inside the lists nested in them too: the fields written `as`, `rest_as`, `exiled_as`
/// and `revealed_as`, sorted.
pub fn bound_names(effects: &[Effect]) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(value) = serde_json::to_value(effects) {
        collect_names(&value, &mut names);
    }
    names.sort();
    names.dedup();
    names
}

/// The names an adding `Bind` in `effects` gathers into, which a repeat keeps across its passes.
pub fn gathered_names(effects: &[Effect]) -> Vec<String> {
    fn walk(value: &serde_json::Value, names: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(fields) => {
                if let Some(bind) = fields.get("Bind")
                    && bind.get("adds") == Some(&serde_json::Value::Bool(true))
                    && let Some(name) = bind.get("as").and_then(serde_json::Value::as_str)
                {
                    names.push(name.to_owned());
                }
                fields.values().for_each(|inner| walk(inner, names));
            }
            serde_json::Value::Array(items) => items.iter().for_each(|item| walk(item, names)),
            _ => {}
        }
    }
    let mut names = Vec::new();
    if let Ok(value) = serde_json::to_value(effects) {
        walk(&value, &mut names);
    }
    names
}

fn collect_names(value: &serde_json::Value, names: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(fields) => {
            for (key, inner) in fields {
                match inner.as_str() {
                    Some(name)
                        if matches!(
                            key.as_str(),
                            "as" | "rest_as" | "exiled_as" | "revealed_as"
                        ) =>
                    {
                        names.push(name.to_owned());
                    }
                    _ => collect_names(inner, names),
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_names(item, names);
            }
        }
        _ => {}
    }
}

/// The factor of `MultiplyCounters` when none is written: counters are doubled.
const fn two() -> u32 {
    2
}

/// Whether a factor is the default one, so serialization can leave it out (serde hands over a reference).
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_two(factor: &u32) -> bool {
    *factor == 2
}

/// The steps that exile cards from the top of the library until one matches `filter`, let the player cast it free (and do
/// `otherwise` when they do not) and put every card exiled that is still in exile on the bottom in a random order.
fn exile_cast_bottom(filter: Selector, at_most: Amount, otherwise: Vec<Effect>) -> Vec<Effect> {
    vec![
        Effect::ExileUntil {
            who: Ref::You,
            filter,
            total: None,
            r120_count: None,
            bind: FOUND.to_owned(),
            exiled_as: EXILED.to_owned(),
        },
        Effect::CastFromZone {
            at_most: Some(at_most),
            spell: None,
            rather: None,
            additional: None,
            spend_as: SpendAs::default(),
            who: Ref::You,
            what: Ref::Bound(FOUND.to_owned()),
            free: true,
            play: false,
            way: None,
            transformed: false,
            bind: None,
            otherwise,
            must: false,
        },
        Effect::Move {
            what: Ref::Bound(EXILED.to_owned()),
            to: Destination::Library {
                place: Place::Bottom,
                order: Some(Order::Random),
            },
            bind: None,
        },
    ]
}

/// The steps of discover N (CR 701.57a): the first nonland card of mana value `count` or less is cast free or put into the
/// hand, and the cards exiled with it go to the bottom of the library; then the discover is logged
/// with the card found and its value.
pub fn discover(count: Amount) -> Vec<Effect> {
    let log = Effect::Performed {
        action: crate::did::Action::Discovered,
        who: Ref::You,
        times: Amount::one(),
        card: Some(Ref::Bound(FOUND.to_owned())),
        value: Some(count.clone()),
        to: None,
    };
    let mut steps = exile_cast_bottom(
        Selector(vec![
            Pred::Not(Box::new(Pred::Type(CardType::Land))),
            Pred::Compare {
                stat: StatKind::ManaValue,
                op: Cmp::Le,
                to: count.clone(),
            },
        ]),
        count,
        vec![Effect::Move {
            what: Ref::Bound(FOUND.to_owned()),
            to: Destination::Hand,
            bind: None,
        }],
    );
    steps.push(log);
    steps
}

/// The steps of cascade (CR 702.85a): the first nonland card of lesser mana value than the source, the spell that cascades,
/// may be cast free, and the cards exiled with it go to the bottom of the library. Before the cast, the controller may put
/// a land card from among the exiled cards onto the battlefield tapped for each `GameRule::R122CascadeLand` they hold.
pub fn cascade() -> Vec<Effect> {
    let mut steps = r122_cascade_steps();
    let lands = Selector(vec![
        Pred::In(ZoneKind::Exile),
        Pred::Is(Ref::Bound(EXILED.to_owned())),
        Pred::Type(CardType::Land),
    ]);
    let land = "r122_land".to_owned();
    steps.splice(
        1..1,
        [
            Effect::Choose {
                who: Ref::You,
                from: Ref::Each(lands),
                count: Bounds {
                    min: Amount::Fixed(0),
                    max: Some(Amount::R122CascadeLands),
                },
                bind: land.clone(),
                rest_as: None,
                differ: None,
            },
            Effect::Move {
                what: Ref::Bound(land),
                to: Destination::Battlefield {
                    tapped: true,
                    under: None,
                    transformed: false,
                    counters: Vec::new(),
                },
                bind: None,
            },
        ],
    );
    steps
}

/// The exiling, the cast and the move to the bottom of cascade.
fn r122_cascade_steps() -> Vec<Effect> {
    let own = Amount::Stat {
        of: Ref::This,
        stat: StatKind::ManaValue,
    };
    exile_cast_bottom(
        Selector(vec![
            Pred::Not(Box::new(Pred::Type(CardType::Land))),
            Pred::Compare {
                stat: StatKind::ManaValue,
                op: Cmp::Lt,
                to: own.clone(),
            },
        ]),
        // "Less than" is at most one less.
        Amount::Sum(vec![own, Amount::Fixed(-1)]),
        Vec::new(),
    )
}

/// The name the cards an impulse draw exiles are bound to.
pub const IMPULSE: &str = "impulse";

/// The steps of an impulse draw: the controller exiles the top `count` cards of their library face up and may play them
/// (cast them, or play a land among them) until `duration` ends (CR 601.3, 305.1). A card that leaves exile is a new object
/// the permission no longer covers.
pub fn impulse(count: Amount, duration: Duration) -> Vec<Effect> {
    vec![
        Effect::ExileTop {
            who: Ref::You,
            count,
            bind: IMPULSE.to_owned(),
            sealed: false,
            bottom: false,
            r406_held_by: None,
        },
        Effect::Rule {
            rule: GameRule::MayCast(CastPermission {
                rather: None,
                who: Ref::You,
                what: Selector::default(),
                from: Some(ZoneKind::Exile),
                free: false,
                flash: false,
                only: Some(Ref::Bound(IMPULSE.to_owned())),
                play: true,
                once: false,
                any_turn: false,
                additional: None,
                spend_as: crate::modify::SpendAs::Normal,
                when: None,
                any_cast: false,
                riders: Vec::new(),
                limit: None,
            }),
            duration,
        },
    ]
}

/// The name the cards a hideaway permanent looks at are bound to.
pub const LOOKED: &str = "looked";

/// The name the card a hideaway permanent exiles face down is bound to.
pub const HIDDEN: &str = "hidden";

/// The name the cards a hideaway permanent puts on the bottom are bound to.
pub const UNHIDDEN: &str = "unhidden";

/// The steps of hideaway N (CR 702.75a): the controller looks at the top `count` cards of their library, exiles one face
/// down, linked to the source, and puts the rest on the bottom in a random order.
pub fn hideaway(count: Amount) -> Vec<Effect> {
    vec![
        Effect::LookAtTop {
            who: Ref::You,
            count,
            bind: LOOKED.to_owned(),
        },
        Effect::Choose {
            who: Ref::You,
            from: Ref::Bound(LOOKED.to_owned()),
            count: Bounds::default(),
            bind: HIDDEN.to_owned(),
            rest_as: Some(UNHIDDEN.to_owned()),
            differ: None,
        },
        Effect::ExileHidden {
            what: Ref::Bound(HIDDEN.to_owned()),
            held: false,
            sealed: false,
            bind: None,
        },
        Effect::Move {
            what: Ref::Bound(UNHIDDEN.to_owned()),
            to: Destination::Library {
                place: Place::Bottom,
                order: Some(Order::Random),
            },
            bind: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    //! Goal: effects read and write the compact forms card files use, with defaults left out, and refuse what is not a field.
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::draw_one(Effect::Draw { bind: None, who: Ref::You, count: Amount::one() }, r#"{"Draw":{}}"#)]
    #[case::opponent_draws(
        Effect::Draw { bind: None, who: Ref::Target(0), count: Amount::Fixed(2) },
        r#"{"Draw":{"who":{"Target":0},"count":2}}"#
    )]
    #[case::bolt(
        Effect::DealDamage { excess: None, source: None, to: Ref::Target(0), amount: Amount::Fixed(3), unpreventable: false },
        r#"{"DealDamage":{"to":{"Target":0},"amount":3}}"#
    )]
    #[case::wrath(
        Effect::Destroy { what: Ref::Each(Selector(vec![Pred::Type(CardType::Creature)])), regenerate: false, bind: None },
        r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"}]},"regenerate":false}}"#
    )]
    #[case::destroy_default(
        Effect::Destroy { what: Ref::Target(0), regenerate: true, bind: None },
        r#"{"Destroy":{"what":{"Target":0}}}"#
    )]
    #[case::move_to_battlefield_tapped(
        Effect::Move { what: Ref::Bound("land".into()), to: Destination::Battlefield { tapped: true, under: None, transformed: false, counters: vec![] }, bind: None },
        r#"{"Move":{"what":{"Bound":"land"},"to":{"Battlefield":{"tapped":true}}}}"#
    )]
    #[case::search(
        Effect::Search { who: Ref::You, of: None, zone: ZoneKind::Library, also: Vec::new(), filter: Selector(vec![Pred::Supertype(mtg_core::card::Supertype::Basic)]), count: Bounds::default(), reveal: false, distinct: false, differ: None, bind: "land".into() },
        r#"{"Search":{"filter":[{"Supertype":"Basic"}],"as":"land"}}"#
    )]
    #[case::search_of_several_zones(
        Effect::Search { who: Ref::You, of: None, zone: ZoneKind::Library, also: vec![ZoneKind::Hand, ZoneKind::Graveyard], filter: Selector(vec![Pred::Subtype(mtg_core::card::Subtype("Rune".into()))]), count: Bounds::default(), reveal: false, distinct: false, differ: None, bind: "rune".into() },
        r#"{"Search":{"also":["Hand","Graveyard"],"filter":[{"Subtype":"Rune"}],"as":"rune"}}"#
    )]
    #[case::search_of_another_player(
        Effect::Search { who: Ref::You, of: Some(Ref::Opponents), zone: ZoneKind::Library, also: Vec::new(), filter: Selector(vec![]), count: Bounds::default(), reveal: false, distinct: false, differ: None, bind: "it".into() },
        r#"{"Search":{"of":"Opponents","filter":[],"as":"it"}}"#
    )]
    #[case::conjure(
        Effect::Conjure { who: Ref::You, name: "Lightning Bolt".into(), zone: ZoneKind::Hand, count: Amount::Fixed(2) },
        r#"{"Conjure":{"name":"Lightning Bolt","zone":"Hand","count":2}}"#
    )]
    #[case::seek(
        Effect::Seek { who: Ref::Opponents, filter: Selector(vec![Pred::Supertype(mtg_core::card::Supertype::Basic)]), count: Amount::one() },
        r#"{"Seek":{"who":"Opponents","filter":[{"Supertype":"Basic"}]}}"#
    )]
    #[case::pay(
        Effect::Pay { who: Ref::Triggering, cost: Cost::mana("{1}".parse().unwrap()), times: Amount::one(), paid: vec![], unpaid: vec![Effect::Draw { bind: None, who: Ref::You, count: Amount::one() }] },
        r#"{"Pay":{"who":"Triggering","cost":"{1}","unpaid":[{"Draw":{}}]}}"#
    )]
    #[case::put_a_poison_counter_on_a_player(
        Effect::PutCounters { on: Ref::Target(0), counter: CounterKind::Poison, count: Amount::one(), by: None },
        r#"{"PutCounters":{"on":{"Target":0},"counter":"poison"}}"#
    )]
    #[case::remove_all_the_counters_of_a_kind(
        Effect::RemoveCounters { from: Ref::This, counter: Some(CounterKind::Other("energy".into())), count: Amount::Counters { on: Ref::This, counter: CounterKind::Other("energy".into()) }, up_to: false },
        r#"{"RemoveCounters":{"from":"This","counter":{"Other":"energy"},"count":{"Counters":{"on":"This","counter":{"Other":"energy"}}}}}"#
    )]
    #[case::w2f_up_to_three_of_any_kind(
        Effect::RemoveCounters { from: Ref::Target(0), counter: None, count: Amount::Fixed(3), up_to: true },
        r#"{"RemoveCounters":{"from":{"Target":0},"count":3,"up_to":true}}"#
    )]
    #[case::remove_all_counters(
        Effect::RemoveAllCounters { from: Ref::Target(0), counter: None },
        r#"{"RemoveAllCounters":{"from":{"Target":0}}}"#
    )]
    #[case::double_the_counters_of_a_kind(
        Effect::MultiplyCounters { on: Ref::This, counter: Some(CounterKind::PlusOnePlusOne), factor: 2 },
        r#"{"MultiplyCounters":{"on":"This","counter":"+1/+1"}}"#
    )]
    #[case::triple_each_kind(
        Effect::MultiplyCounters { on: Ref::Target(0), counter: None, factor: 3 },
        r#"{"MultiplyCounters":{"on":{"Target":0},"factor":3}}"#
    )]
    #[case::repeat_for_each_opponent(
        Effect::RepeatEach { over: Ref::Opponents, bind: "foe".to_owned(), effects: vec![Effect::Draw { bind: None, who: Ref::Bound("foe".to_owned()), count: Amount::one() }] },
        r#"{"RepeatEach":{"over":"Opponents","as":"foe","effects":[{"Draw":{"who":{"Bound":"foe"}}}]}}"#
    )]
    #[case::a_bind_that_adds(
        Effect::Bind { what: Ref::Bound("pick".to_owned()), bind: "picks".to_owned(), adds: true },
        r#"{"Bind":{"what":{"Bound":"pick"},"as":"picks","adds":true}}"#
    )]
    #[case::roll_a_die_with_a_table(
        Effect::RollDice { who: Ref::You, sides: 20, dice: 1, choose: false, plus: Amount::Fixed(2), highest: None, count: None, results: vec![DieRow { from: 1, to: Some(9), effects: vec![Effect::Shuffle { who: Ref::You }] }, DieRow { from: 10, to: None, effects: vec![Effect::Shuffle { who: Ref::You }] }] },
        r#"{"RollDice":{"sides":20,"plus":2,"results":[{"from":1,"to":9,"effects":[{"Shuffle":{}}]},{"from":10,"effects":[{"Shuffle":{}}]}]}}"#
    )]
    #[case::flip_a_coin(
        Effect::FlipCoin { who: Ref::You, win: vec![Effect::Draw { bind: None, who: Ref::You, count: Amount::one() }], lose: Vec::new(), lose_first: false, until: false, won_as: None, heads: false, count: None },
        r#"{"FlipCoin":{"win":[{"Draw":{}}]}}"#
    )]
    #[case::flip_until_a_loss(
        Effect::FlipCoin { who: Ref::You, win: Vec::new(), lose: Vec::new(), lose_first: false, until: true, won_as: None, heads: false, count: None },
        r#"{"FlipCoin":{"until":true}}"#
    )]
    #[case::flip_several_coins(
        Effect::FlipCoin { who: Ref::You, win: Vec::new(), lose: Vec::new(), lose_first: false, until: false, won_as: Some("won".into()), heads: false, count: Some(Amount::X) },
        r#"{"FlipCoin":{"won_as":"won","count":"X"}}"#
    )]
    #[case::clash_and_repeat(
        Effect::Clash { who: Ref::You, win: vec![Effect::Draw { bind: None, who: Ref::You, count: Amount::one() }], lose: Vec::new(), until: true, with: None },
        r#"{"Clash":{"win":[{"Draw":{}}],"until":true}}"#
    )]
    #[case::lose_game(Effect::LoseGame { who: Ref::Opponents }, r#"{"LoseGame":{"who":"Opponents"}}"#)]
    #[case::draw_game(Effect::DrawGame {}, r#"{"DrawGame":{}}"#)]
    #[case::set_life(Effect::SetLife { who: Ref::You, amount: Amount::Fixed(1) }, r#"{"SetLife":{"amount":1}}"#)]
    #[case::exchange_life(Effect::ExchangeLife { who: Ref::You, with: Ref::Opponents }, r#"{"ExchangeLife":{"with":"Opponents"}}"#)]
    #[case::exchange_life_with_toughness(Effect::ExchangeLifeWithToughness { who: Ref::You, what: Ref::This }, r#"{"ExchangeLifeWithToughness":{"what":"This"}}"#)]
    #[case::remove_damage(Effect::RemoveDamage { what: Ref::This }, r#"{"RemoveDamage":{"what":"This"}}"#)]
    #[case::repeat_while(
        Effect::RepeatWhile { condition: Condition::YourTurn, effects: vec![Effect::Draw { bind: None, who: Ref::You, count: Amount::one() }], most: 3, times: None, at_least_once: false, ask: None },
        r#"{"RepeatWhile":{"condition":"YourTurn","effects":[{"Draw":{}}],"most":3}}"#
    )]
    #[case::separate_piles(
        Effect::SeparatePiles { who: Ref::You, what: Ref::This, face_down: FaceDownPiles::None, chooser: Ref::Opponents, chosen_as: "a".to_owned(), rest_as: "b".to_owned() },
        r#"{"SeparatePiles":{"what":"This","chooser":"Opponents","as":"a","rest_as":"b"}}"#
    )]
    #[case::vote_on_two_names(
        Effect::Vote { options: VoteFor::Named(vec!["time".to_owned(), "knowledge".to_owned()]), secret: true, bind: None, tally: None, up_to: false },
        r#"{"Vote":{"options":{"Named":["time","knowledge"]},"secret":true}}"#
    )]
    #[case::c10_vp_chaos_ensues(
        Effect::Planechase { act: PlanarAct::ChaosEnsues },
        r#"{"Planechase":{"act":"ChaosEnsues"}}"#
    )]
    #[case::choose_a_number(
        Effect::ChooseValue { who: Ref::You, kind: ValueKind::Number(Amount::Fixed(1), Amount::X), bind: "n".to_owned() },
        r#"{"ChooseValue":{"kind":{"Number":[1,"X"]},"as":"n"}}"#
    )]
    #[case::choose_a_name(
        Effect::ChooseValue { who: Ref::Opponents, kind: ValueKind::CardName(Selector(vec![Pred::Type(CardType::Land)])), bind: "n".to_owned() },
        r#"{"ChooseValue":{"who":"Opponents","kind":{"CardName":[{"Type":"Land"}]},"as":"n"}}"#
    )]
    #[case::choose_a_word(
        Effect::ChooseValue { who: Ref::You, kind: ValueKind::Options(vec!["odd".to_owned(), "even".to_owned()]), bind: "n".to_owned() },
        r#"{"ChooseValue":{"kind":{"Options":["odd","even"]},"as":"n"}}"#
    )]
    #[case::choose_a_color(
        Effect::ChooseValue { who: Ref::You, kind: ValueKind::Color, bind: "c".to_owned() },
        r#"{"ChooseValue":{"kind":"Color","as":"c"}}"#
    )]
    #[case::vote_on_objects(
        Effect::Vote { options: VoteFor::Of(Ref::Each(Selector(vec![Pred::In(ZoneKind::Battlefield)]))), secret: false, bind: Some("top".to_owned()), tally: None, up_to: false },
        r#"{"Vote":{"options":{"Of":{"Each":[{"In":"Battlefield"}]}},"as":"top"}}"#
    )]
    #[case::w2d_villainous_choice(
        Effect::VillainousChoice { who: Ref::Triggering, first: vec![Effect::Draw { bind: None, who: Ref::You, count: Amount::Fixed(1) }], second: Vec::new(), they: true },
        r#"{"VillainousChoice":{"who":"Triggering","first":[{"Draw":{}}],"second":[],"they":true}}"#
    )]
    #[case::dk1c5_either(
        Effect::Either { first: vec![Effect::Draw { bind: None, who: Ref::You, count: Amount::Fixed(1) }], second: vec![Effect::UnlockDoor { who: Ref::You }] },
        r#"{"Either":{"first":[{"Draw":{}}],"second":[{"UnlockDoor":{}}]}}"#
    )]
    #[case::r1c_one_of(
        Effect::OneOf { who: Ref::Triggering, options: vec![vec![Effect::Draw { bind: None, who: Ref::You, count: Amount::Fixed(1) }], vec![Effect::UnlockDoor { who: Ref::You }], Vec::new()] },
        r#"{"OneOf":{"who":"Triggering","options":[[{"Draw":{}}],[{"UnlockDoor":{}}],[]]}}"#
    )]
    #[case::r1c_one_of_by_you(
        Effect::OneOf { who: Ref::You, options: vec![Vec::new(), Vec::new()] },
        r#"{"OneOf":{"options":[[],[]]}}"#
    )]
    #[case::attach_the_source_to_a_target(
        Effect::Attach { what: Ref::This, to: Ref::Target(0), bind: None },
        r#"{"Attach":{"what":"This","to":{"Target":0}}}"#
    )]
    #[case::unattach_the_source(Effect::Unattach { what: Ref::This }, r#"{"Unattach":{"what":"This"}}"#)]
    #[case::move_two_counters(
        Effect::MoveCounters { from: Ref::Target(0), to: Ref::Target(1), counter: Some(CounterKind::PlusOnePlusOne), count: Amount::Fixed(2), up_to: false },
        r#"{"MoveCounters":{"from":{"Target":0},"to":{"Target":1},"counter":"+1/+1","count":2}}"#
    )]
    fn effects_have_stable_json(#[case] value: Effect, #[case] json: &str) {
        assert_eq!(serde_json::to_string(&value).unwrap(), json);
        assert_eq!(serde_json::from_str::<Effect>(json).unwrap(), value);
    }

    #[rstest]
    #[case::nothing_bound(r#"[{"Draw":{}}]"#, &[])]
    #[case::one_name(r#"[{"LookAtTop":{"as":"looked"}}]"#, &["looked"])]
    #[case::the_names_of_a_choice(r#"[{"Choose":{"from":"Opponents","as":"one","rest_as":"others"}}]"#, &["one", "others"])]
    #[case::the_names_of_a_reveal(r#"[{"RevealUntil":{"filter":[],"as":"found","revealed_as":"seen"}}]"#, &["found", "seen"])]
    #[case::inside_nested_lists(
        r#"[{"If":{"condition":"YourTurn","then":[{"ExileTop":{"as":"top"}}],"otherwise":[{"RepeatEach":{"over":"Opponents","as":"foe","effects":[{"ExileTop":{"as":"inner"}}]}}]}}]"#,
        &["foe", "inner", "top"]
    )]
    fn the_names_effects_bind_are_found_in_nested_lists(
        #[case] json: &str,
        #[case] expected: &[&str],
    ) {
        let effects: Vec<Effect> = serde_json::from_str(json).unwrap();
        assert_eq!(bound_names(&effects), expected);
    }

    #[rstest]
    #[case::unknown_field(r#"{"Draw":{"cards":2}}"#, "unknown field `cards`")]
    #[case::unknown_variant(r#"{"Teleport":{}}"#, "unknown variant `Teleport`")]
    #[case::missing_field(r#"{"DealDamage":{"amount":3}}"#, "missing field `to`")]
    #[case::bad_bind(r#"{"LookAtTop":{}}"#, "missing field `as`")]
    fn bad_effects_say_why(#[case] json: &str, #[case] expected: &str) {
        let error = serde_json::from_str::<Effect>(json)
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{error}");
    }
}
