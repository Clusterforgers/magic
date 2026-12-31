//! Decisions the engine asks for and the answers it accepts.
//!
//! A [`Decision`] lists every legal option; an [`Answer`] must be built from exactly those.

use mtg_core::ids::{EffectId, ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaType};
use serde::{Deserialize, Serialize};

use crate::abilities::AbilityRef;
use crate::choose::{
    BarredOption, CardsChoice, CardsOptions, CostsChoice, CostsOptions, CountersChoice,
    CountersOptions, DivideChoice, DivideOptions, ModeChoice, ModeOptions, NameChoice, NameOptions,
    NumberChoice, NumberOptions, OptionChoice, OptionOptions, OrderChoice, OrderOptions,
    ReplacementChoice, ReplacementOptions, ScryChoice, ScryOptions, TargetChoice, TargetOptions,
    TriggersChoice, TriggersOptions, YesNoChoice, YesNoOptions,
};
use crate::combat::{AttackTarget, DamageTarget};
use crate::help::{Help, Offered};
use crate::mana::{AskedWhy, ManaOption, ManaPool, ManaSource, Payment};
use crate::manual::ManualAction;
use crate::spend::Spend;

/// A question for one player together with all of their legal options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Decision {
    /// Who must answer.
    pub player: PlayerId,
    /// What is asked, with the legal options inside.
    pub kind: DecisionKind,
}

/// The kind of decision, each variant carrying its exhaustive options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum DecisionKind {
    /// Keep the opening hand or take a mulligan.
    Mulligan(MulliganOptions),
    /// Choose cards to put on the bottom of the library after keeping.
    BottomCards(BottomOptions),
    /// Act with priority or pass.
    Priority(Box<PriorityOptions>),
    /// Pay the mana cost of the spell being cast.
    PayMana(PayOptions),
    /// Declare attackers.
    DeclareAttackers(AttackOptions),
    /// Declare blockers.
    DeclareBlockers(BlockOptions),
    /// Divide an attacker's combat damage among its blockers.
    AssignDamage(DamageOptions),
    /// Discard down to maximum hand size.
    Discard(DiscardOptions),
    /// Choose the targets of one target specification as a spell or ability goes on the stack.
    ChooseTargets(TargetOptions),
    /// Choose the modes of a modal spell or ability.
    ChooseMode(ModeOptions),
    /// Choose a number (X, or "any number").
    ChooseNumber(NumberOptions),
    /// Name a card (CR 201.3); the answer is text.
    ChooseName(NameOptions),
    /// Divide damage or counters among the targets.
    DivideAmount(DivideOptions),
    /// Choose which counters a cost removes from among several permanents.
    RemoveCounters(CountersOptions),
    /// Choose cards from a list; any seat may be asked.
    ChooseCards(CardsOptions),
    /// Put cards in an order; any seat may be asked.
    OrderCards(OrderOptions),
    /// Split the cards looked at into a top pile and a bottom pile and order both; any seat may be asked.
    Scry(ScryOptions),
    /// Answer a "may" or a "pay or not"; any seat may be asked.
    YesNo(YesNoOptions),
    /// Choose one of a short list (a colour, a player, a name); any seat may be asked.
    ChooseOption(OptionOptions),
    /// Choose which optional costs to pay.
    ChooseCosts(CostsOptions),
    /// Order the triggered abilities that go on the stack together.
    OrderTriggers(TriggersOptions),
    /// Choose which replacement effect applies first.
    ChooseReplacement(ReplacementOptions),
    /// Repeat a loop a number of times or stop it (CR 732): asked of the player whose choice drives it.
    Loop(crate::loops::LoopOptions),
    /// Choose dice of a roll just made: which to reroll, or which roll to ignore (CR 706.2b, 706.6).
    R706ChooseDice(crate::r706_dice::R706DiceOptions),
    /// Divide creatures into piles instead of declaring blockers (`Rule::R509BlockPiles`, CR 509.1).
    R509BlockPiles(crate::r509_piles::R509PilesOptions),
    /// Assign creatures that are in no sector to sectors of space sculptor (`p170a_sectors`).
    P170aAssignSectors(crate::p170a_sectors::P170aSectorsOptions),
}

impl DecisionKind {
    /// Whether this question of an announcement may be answered with `Answer::Undo`.
    pub const fn can_undo(&self) -> bool {
        match self {
            DecisionKind::PayMana(options) => options.can_cancel,
            DecisionKind::ChooseTargets(options) => options.can_cancel,
            DecisionKind::ChooseMode(options) => options.can_cancel,
            DecisionKind::ChooseNumber(options) => options.can_cancel,
            DecisionKind::DivideAmount(options) => options.can_cancel,
            DecisionKind::RemoveCounters(options) => options.can_cancel,
            DecisionKind::ChooseCards(options) => options.can_cancel,
            DecisionKind::ChooseOption(options) => options.can_cancel,
            DecisionKind::ChooseCosts(options) => options.can_cancel,
            _ => false,
        }
    }

    /// Short name used in error messages.
    pub const fn name(&self) -> &'static str {
        match self {
            DecisionKind::Mulligan(_) => "mulligan",
            DecisionKind::BottomCards(_) => "bottom-cards",
            DecisionKind::Priority(_) => "priority",
            DecisionKind::PayMana(_) => "pay-mana",
            DecisionKind::DeclareAttackers(_) => "declare-attackers",
            DecisionKind::DeclareBlockers(_) => "declare-blockers",
            DecisionKind::AssignDamage(_) => "assign-damage",
            DecisionKind::Discard(_) => "discard",
            DecisionKind::ChooseTargets(_) => "choose-targets",
            DecisionKind::ChooseMode(_) => "choose-mode",
            DecisionKind::ChooseNumber(_) => "choose-number",
            DecisionKind::ChooseName(_) => "choose-name",
            DecisionKind::DivideAmount(_) => "divide-amount",
            DecisionKind::RemoveCounters(_) => "remove-counters",
            DecisionKind::ChooseCards(_) => "choose-cards",
            DecisionKind::OrderCards(_) => "order-cards",
            DecisionKind::Scry(_) => "scry",
            DecisionKind::YesNo(_) => "yes-no",
            DecisionKind::ChooseOption(_) => "choose-option",
            DecisionKind::ChooseCosts(_) => "choose-costs",
            DecisionKind::OrderTriggers(_) => "order-triggers",
            DecisionKind::ChooseReplacement(_) => "choose-replacement",
            DecisionKind::Loop(_) => "loop",
            DecisionKind::R706ChooseDice(_) => "r706-choose-dice",
            DecisionKind::R509BlockPiles(_) => "r509-block-piles",
            DecisionKind::P170aAssignSectors(_) => "p170a-assign-sectors",
        }
    }
}

/// Options for the keep-or-mulligan decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MulliganOptions {
    /// The hand being judged.
    pub hand: Vec<ObjectId>,
    /// Mulligans already taken.
    pub mulligans_taken: u32,
    /// Whether another mulligan is allowed.
    pub can_mulligan: bool,
    /// Mulligans this format does not charge a card for (CR 103.5c gives Commander one).
    pub free_mulligans: u32,
    /// Cards put on the bottom if the hand is kept now: the count the bottom decision will ask for.
    pub bottom_if_keep: usize,
    /// Cards put on the bottom if the hand drawn by one more mulligan is kept (equals `bottom_if_keep` when it is free).
    pub bottom_if_mulligan: usize,
    /// Cards in the hand one more mulligan draws, as the table's mulligan style sizes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand_if_mulligan: Option<usize>,
    /// Cards scried after keeping this hand; left out when none are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub scry_if_keep: Option<usize>,
    /// Cards scried after keeping the hand one more mulligan draws; left out when none are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub scry_if_mulligan: Option<usize>,
    /// The cards in the hand that let it be exiled and as many drawn instead (Serum Powder, CR 103.5); left out when none
    /// is there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub r115_powders: Vec<ObjectId>,
}

/// Options for choosing cards to bottom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BottomOptions {
    /// Cards in hand to choose from.
    pub hand: Vec<ObjectId>,
    /// Exactly this many must be chosen.
    pub count: usize,
}

/// Everything a player can do while holding priority.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PriorityOptions {
    /// Lands that can be played now.
    pub playable_lands: Vec<ObjectId>,
    /// Spells that can be cast now with the mana available.
    pub castable: Vec<ObjectId>,
    /// Mana abilities that can be activated now.
    pub mana_abilities: Vec<ManaOption>,
    /// Abilities that are not mana abilities and can be activated now; a player who has one has something to do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<AbilityRef>>", optional))]
    pub abilities: Vec<AbilityRef>,
    /// Cards in the hand that can be suspended now (a special action that does not use the stack, CR 702.62).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub suspendable: Vec<ObjectId>,
    /// Cards in the hand that can be foretold now (a special action during their owner's turn that does not use the stack, CR 702.143).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub foretellable: Vec<ObjectId>,
    /// Cards in the hand that can be plotted now (a special action at sorcery timing that does not use the stack, CR 702.170).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub plottable: Vec<ObjectId>,
    /// Cards in the hand their owner may discard now (Circling Vultures: a special action that does not use the stack,
    /// CR 116.2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub r120_discardable: Vec<ObjectId>,
    /// Face-down permanents their controller can turn face up now (a special action that does not use the stack, CR 702.37e).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub turnable: Vec<ObjectId>,
    /// The locked doors of Rooms the holder can unlock now (a special action at sorcery timing for the door's mana cost that
    /// does not use the stack, CR 709.5e): the Room, the door and its name and cost.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<FaceOption>>", optional))]
    pub unlockable: Vec<FaceOption>,
    /// The effects the holder can end now by paying (a special action that does not use the stack, CR 116.2c): "you may
    /// pay {W} to end this effect".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<PaidEnd>>", optional))]
    pub endable: Vec<PaidEnd>,
    /// The sources whose effects the holder can ignore until end of turn by paying (a special action that does not use
    /// the stack): "Any player may pay {2} for that player to ignore this effect until end of turn."
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<PaidIgnore>>", optional))]
    pub ignorable: Vec<PaidIgnore>,
    /// The rule effects whose holder can pay now to do what they say (a special action that does not use the stack, CR
    /// 116.2): "Until end of turn, you may pay {1} any time you could cast an instant. If you do, ..." (`r114_pay_to_do`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<R114PaidDo>>", optional))]
    pub r114_payable: Vec<R114PaidDo>,
    /// Whether the holder can put their companion into their hand now: a special action (CR 702.139) for {3} at sorcery
    /// timing, once a game.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub companion: bool,
    /// The faces of the cards with several faces that can be cast or played now, with their costs: a split card's halves, an
    /// Adventure, the back face of a modal double-faced card. `castable` and `playable_lands` list the card itself. A
    /// prepared permanent whose spell its controller can cast is listed with its spell face, marked
    /// `prepared`, and no entry in `castable` (`PriorityAction::CastPrepared`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<FaceOption>>", optional))]
    pub faces: Vec<FaceOption>,
    /// The cards of the holder's hand and command zone that `castable` and `playable_lands` leave out (one with another play,
    /// its land side or suspend, too), then those of the other zones
    /// a way to cast or a permission to play names for the holder (a graveyard, exile, the top of their library), each
    /// with why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<UnplayableCard>>", optional))]
    pub unplayable: Vec<UnplayableCard>,
    /// The activated abilities of the holder's permanents that `abilities` leaves out, each with why, in battlefield order.
    /// Mana abilities and abilities whose costs the engine does not pay are not listed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<InactiveAbility>>", optional))]
    pub inactive: Vec<InactiveAbility>,
    /// The sources the holder tapped for mana since they last did anything else, each with why its activation cannot be
    /// undone, if it cannot (`mana_undo.rs`); `PriorityAction::UndoMana` undoes one that can. Only
    /// `Engine::offered_decision` fills it: `Engine::decision` leaves it empty, so a rebuilt engine asks the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<crate::mana_undo::ManaUndo>>", optional)
    )]
    pub undo_mana: Vec<crate::mana_undo::ManaUndo>,
    /// Whether anything useful can be done now: a land to play, a spell to cast or an ability that is not a
    /// mana ability. Tapping for mana alone never counts, so a player with only `mana_abilities` has nothing to do.
    pub can_act: bool,
    /// Passing is always legal.
    pub can_pass: bool,
}

/// A card the holder cannot play now, and why: from their hand, their command zone or another zone a way names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct UnplayableCard {
    /// The card.
    pub card: ObjectId,
    /// The first reason found, in the order of [`Unplayable`].
    pub reason: Unplayable,
    /// The detail of the reason, when the engine can name it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub why: Option<Why>,
    /// Every way to cast a card that has two or more (its faces, else its ways), each with why it cannot be used now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BarredOption>>", optional))]
    pub options: Vec<BarredOption>,
}

/// An activated ability of the holder's permanent that cannot be activated now, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InactiveAbility {
    /// The ability.
    pub ability: AbilityRef,
    /// The first reason found.
    pub reason: Unplayable,
    /// The detail of the reason, when the engine can name it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub why: Option<Why>,
}

/// A play the engine refused (`IllegalAnswer::Refused`): the card or the source of the ability, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Refusal {
    /// The card or the permanent whose ability was refused.
    pub object: ObjectId,
    /// The ability, for an activation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ability: Option<AbilityRef>,
    /// The reason.
    pub reason: Unplayable,
    /// The detail of the reason, when the engine can name it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub why: Option<Why>,
}

/// A kind of mana a cost asks more of than the player can make ([`Why::Mana`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ShortMana {
    /// The kind.
    pub kind: ManaType,
    /// The most of it the pool and the untapped sources can make.
    pub at_hand: u32,
}

/// The detail of an [`Unplayable`] reason, for the player's words (`docs/engine.md`, Refusals). It is worked out by the
/// same checks that decide the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Why {
    /// A target with no legal choice: what it must be, in the words of the card's target ("a creature spell you
    /// control"), and where such a target is.
    Target {
        /// What the target must be, with its article.
        needs: String,
        /// Where it is looked for.
        zone: TargetZone,
    },
    /// The mana it costs now, after increases and reductions, against what the player has.
    Mana {
        /// The cost to pay.
        cost: ManaCost,
        /// The most mana the pool and the untapped sources can make, one use of each source.
        at_hand: u32,
        /// The kinds of mana the cost asks that nothing at hand makes.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ManaType>>", optional))]
        missing: Vec<ManaType>,
        /// The kinds of mana the cost asks more of than can be made, with how much of each can, where that is less than
        /// `at_hand`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ShortMana>>", optional))]
        short: Vec<ShortMana>,
        /// The commander tax the cost includes (CR 903.8), for a commander cast from the command zone.
        #[serde(default, skip_serializing_if = "is_zero")]
        #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
        tax: u32,
    },
    /// Only at sorcery speed: its controller's main phase with an empty stack.
    SorcerySpeed,
    /// A condition the card or ability sets for itself does not hold ("Cast this spell only during combat", "Activate
    /// only if ...").
    OwnCondition,
    /// The condition of a way to cast the card, which does not hold now, as the card says it after "if" ("you control a
    /// commander", "an opponent lost life this turn").
    Unmet {
        /// What must hold.
        needs: String,
    },
    /// The ability asks for counters its source does not hold yet ("12+ |" of a station card, "Activate only if ... has
    /// three or more charge counters on it").
    Counters {
        /// The kind, as a card names it ("charge").
        counter: String,
        /// The fewest it takes.
        needs: u32,
        /// How many the source holds.
        has: u32,
    },
    /// A rule in force forbids it: the object that put it in force, with its name, when there is one the player can see.
    ForbiddenBy {
        /// The object.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        source: Option<ObjectId>,
        /// Its name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        name: Option<String>,
        /// The spells a player may cast each turn under the rule when it limits their number ("can't cast more than one
        /// spell each turn"), which the player has cast.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        limit: Option<u32>,
    },
    /// A spell with split second is on the stack (CR 702.61a).
    SplitSecond {
        /// The spell.
        spell: ObjectId,
        /// Its name.
        name: String,
    },
    /// A `{T}` or `{Q}` ability of a creature its controller has not controlled since their latest turn began (CR 302.6).
    SummoningSick,
    /// A `{T}` ability of a permanent that is tapped, or a `{Q}` ability of one that is untapped.
    Tapped,
    /// The ability's limit is spent ("Activate only once each turn", one loyalty ability a turn).
    LimitSpent,
    /// A part of a cost besides mana cannot be paid: what it takes, in the words of the cost ("sacrifice an artifact").
    Part {
        /// What the part takes.
        needs: String,
    },
    /// A cost besides mana cannot be paid: the life, the counters or the objects it takes are not there.
    OtherCost,
    /// The card has no way to be cast from where it is.
    NoWay,
    /// An Aura, bestow or mutate spell has no permanent to go on: what the host must be, in the words of its target.
    Host {
        /// What the host must be, with its article ("a creature").
        needs: String,
        /// How the spell would go on it.
        by: HostBy,
    },
    /// No value of X the player can announce leaves a target: what the target reading X must be, and the values of X
    /// that could be paid.
    XTarget {
        /// What the target must be, with its article ("a creature card with mana value X").
        needs: String,
        /// Where it is looked for.
        zone: TargetZone,
        /// The least X allowed.
        least: u32,
        /// The most X the player can pay.
        most: u32,
    },
    /// The cost cannot be paid for the least X it allows ("X can't be 0"): with the mana it then costs against the mana
    /// at hand when the mana is short, else another part (the counters or objects X counts) is.
    LeastX {
        /// The least X allowed.
        least: u32,
        /// The mana the cost asks at that X, when the mana is what falls short.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        cost: Option<ManaCost>,
        /// The most mana the pool and the untapped sources can make, one use of each source, beside `cost`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        at_hand: Option<u32>,
    },
    /// "Spend only mana of the chosen color": the color its source chose, or none when it chose none, and the mana of that
    /// color at hand.
    ChosenColor {
        /// The chosen color.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        color: Option<mtg_core::color::Color>,
        /// The cost in mana of that color, when a color is chosen.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        cost: Option<ManaCost>,
        /// The most mana of that color the pool and the untapped sources can make, one use of each source.
        at_hand: u32,
    },
}

/// How a spell goes on its host ([`Why::Host`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum HostBy {
    /// An Aura spell enchants it (CR 303.4a).
    Enchant,
    /// A creature cast for its bestow cost enchants it (CR 702.103b).
    Bestow,
    /// A creature cast for its mutate cost merges with it (CR 702.140a).
    Mutate,
}

/// Where a target is looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum TargetZone {
    /// A permanent.
    Battlefield,
    /// A spell or ability on the stack.
    Stack,
    /// A card in a graveyard.
    Graveyard,
    /// A card in exile.
    Exile,
    /// A card in a hand, a library or the command zone.
    Elsewhere,
    /// A player.
    Player,
}

/// Why a card cannot be played now. The variants are looked for in this order; a later one means the card came closer
/// to being playable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Unplayable {
    /// Not at this time: a card without flash outside its caster's main phase with an empty stack.
    Timing,
    /// A land, and no land play is left this turn.
    LandPlayed,
    /// The mana it costs now, after increases and reductions, cannot be paid.
    Mana,
    /// It needs a target and has no legal one.
    Targets,
    /// A cost besides mana cannot be paid: a sacrifice, a discard, or the card has no cost to cast it by.
    Cost,
    /// An effect or rule forbids it now: "can't cast spells", "cast only during ...", split second.
    Restricted,
}

/// An effect its controller may end by paying (CR 116.2c).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PaidEnd {
    /// The effect, named by its first part.
    pub effect: EffectId,
    /// The permanent it changes.
    pub object: ObjectId,
    /// What ending it costs.
    pub cost: ManaCost,
}

/// A rule effect whose holder may pay to do what it says, as often as they like while it lasts (CR 116.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct R114PaidDo {
    /// The rule effect.
    pub effect: EffectId,
    /// The card whose spell began it.
    pub object: ObjectId,
    /// What each payment costs.
    pub cost: ManaCost,
}

/// A source whose effects a player may ignore until end of turn by paying (`GameRule::PayToIgnore`, CR 116.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PaidIgnore {
    /// The source.
    pub object: ObjectId,
    /// The mana ignoring it costs.
    pub cost: ManaCost,
    /// The whole cost as words when it takes more than mana ("Sacrifice a permanent").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub words: Option<String>,
}

/// A face of a card with several faces that a player can cast or play now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FaceOption {
    /// The card.
    pub card: ObjectId,
    /// The face, as its position among the card's faces.
    pub face: u8,
    /// The name of the face.
    pub name: String,
    /// What it costs to cast; none for a land.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost: Option<ManaCost>,
    /// Whether the face is a land to play, not a spell to cast.
    pub land: bool,
    /// Whether `card` is a prepared permanent and the face its spell, cast with `PriorityAction::CastPrepared`.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub prepared: bool,
}

/// Options while paying for a spell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
// Each flag is a separate fact of the wire form the client reads by name.
#[allow(clippy::struct_excessive_bools)]
pub struct PayOptions {
    /// The spell being cast.
    pub spell: ObjectId,
    /// The cost to pay.
    pub cost: ManaCost,
    /// Floating mana that may be spent.
    pub pool: ManaPool,
    /// Mana abilities that may be tapped.
    pub sources: Vec<ManaOption>,
    /// The payer's mana abilities that do more than add mana (a roll, a discard, CR 605.3a): an `Activate` answer activates
    /// one at once and the payment is asked again with its mana; never part of an automatic payment, and left out while
    /// there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<AbilityRef>>", optional))]
    pub announced: Vec<AbilityRef>,
    /// The creatures that may be tapped (`convoke`) and the graveyard cards that may be exiled (`delve`) to pay part of the cost; boxed to keep a decision small, and flat on the wire.
    #[serde(flatten)]
    #[cfg_attr(feature = "ts", ts(flatten))]
    pub help: Box<Offered>,
    /// What the payment is for, which decides what restricted mana may be spent on it; left out means neither a spell nor an ability.
    #[serde(default, skip_serializing_if = "Spend::is_other")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Spend>", optional))]
    pub spend: Box<Spend>,
    /// Whether an automatic payment exists (it does whenever the cast was offered, unless only a payment that takes the last life would do).
    pub auto_available: bool,
    /// The payment the game makes for the player, which "Pay for me" proposes for them to confirm or change; left out
    /// while there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Payment>", optional))]
    pub proposal: Option<Box<Payment>>,
    /// Why the game's payment needs more than plain mana (a Treasure, life, convoke), so "Always pay for me" asks;
    /// left out while plain mana pays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(as = "Option<AskedWhy>", optional))]
    pub asked: Option<Box<AskedWhy>>,
    /// The ability being activated, while the payment is for an activation (cycling from a hand); left out for a spell and
    /// for anything else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(as = "Option<AbilityRef>", optional))]
    pub ability: Option<Box<AbilityRef>>,
    /// Whether the cast may be backed out of; nothing has been paid yet, so it rolls back (CR 601.2).
    pub can_cancel: bool,
    /// Whether the payment is the tax on an attack being declared (CR 508.1h); cancelling returns to the declaration.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub attack: bool,
    /// Whether the payment is the tax on a block being declared (CR 509.1d); cancelling returns to the declaration.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub block: bool,
    /// The payer's life total.
    pub life: i32,
    /// The most life this payment may take: 2 for each Phyrexian symbol in the cost, within the life total (CR 119.4).
    pub max_life: u32,
}

impl PayOptions {
    /// The creatures and cards that may help pay, as the payment functions read them.
    pub fn help(&self) -> Help<'_> {
        self.help.help()
    }
}

/// Whether a count is zero, so serialization can leave it out.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// Whether a flag is off, so serialization can leave it out.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(flag: &bool) -> bool {
    !*flag
}

/// One creature that may attack and the defenders it may attack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AttackerOption {
    /// The creature.
    pub object: ObjectId,
    /// Players and planeswalkers it may attack.
    pub defenders: Vec<AttackTarget>,
    /// What it costs to attack each defender that an effect taxes (CR 508.1h): the attack is declared with the payment.
    /// Left out while it costs nothing to attack any of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<(AttackTarget, ManaCost)>>", optional)
    )]
    pub tax: Vec<(AttackTarget, ManaCost)>,
    /// The life it costs to attack each defender that an effect taxes in life ("pays 2 life for each of those
    /// creatures"), paid as the attack is declared. Left out while no defender costs life.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<(AttackTarget, u32)>>", optional))]
    pub life: Vec<(AttackTarget, u32)>,
    /// It may be exerted as it attacks (CR 701.43): the declaration names it with `Answer::DeclareExerting`. Left out
    /// while it may not.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub exert: bool,
    /// It has banding or "bands with other" (CR 702.22c): the declaration may put it in a band with other attackers through
    /// `Answer::DeclareExerting`. Left out while it has neither.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub banding: bool,
    /// The creatures it may enlist as it attacks (CR 702.154a): untapped creatures its controller controls that have haste or
    /// have been under their control since the turn began; the declaration names one with `Answer::DeclareExerting`, and
    /// none that attacks. Left out while it has no enlist.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub r114_enlist: Vec<ObjectId>,
}

impl AttackerOption {
    /// An attacker that costs nothing to attack with.
    pub fn free(object: ObjectId, defenders: Vec<AttackTarget>) -> Self {
        AttackerOption {
            object,
            defenders,
            tax: Vec::new(),
            life: Vec::new(),
            exert: false,
            banding: false,
            r114_enlist: Vec::new(),
        }
    }

    /// The first defender it may attack for nothing.
    pub fn free_defender(&self) -> Option<AttackTarget> {
        self.defenders.iter().copied().find(|target| {
            !self.tax.iter().any(|(taxed, _)| taxed == target)
                && !self.life.iter().any(|(taxed, _)| taxed == target)
        })
    }
}

/// Attackers that must be blocked by a creature of a kind, each with the creatures of that kind that could block it.
pub type BlockersOfKind = Vec<(ObjectId, Vec<ObjectId>)>;

/// Legal attackers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AttackOptions {
    /// Every creature that may attack; choosing none is legal unless a rule requires an attacker.
    pub attackers: Vec<AttackerOption>,
    /// The creatures among `attackers` that a rule requires to attack (CR 508.1d); the declaration names each of them.
    /// Left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub required: Vec<ObjectId>,
    /// The mana the player can surely spend on what the attack costs, whichever creatures attack (a floor, not a limit):
    /// the mana floating and that of the untapped permanents that are not creatures that may attack. Left out while
    /// nothing is taxed.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub mana: u32,
    /// The most creatures that may attack together (CR 508.1c: "no more than one creature can attack each combat"). Left
    /// out while no rule limits the declaration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub most: Option<usize>,
    /// The most creatures that may attack each limited player or planeswalker together (CR 508.1c: "no more than two
    /// creatures can attack you each combat"). Left out while no rule limits the attacks at one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<(AttackTarget, usize)>>", optional)
    )]
    pub most_at: Vec<(AttackTarget, usize)>,
    /// The creatures among `attackers` that can't attack unless another creature attacks too (CR 508.1d); a declaration
    /// of one of them alone is refused. Left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub cant_alone: Vec<ObjectId>,
    /// The creatures among `attackers` that take part only beside enough others of a kind, or only alone, each with
    /// the creatures that count (CR 508.1c, 509.1b); a declaration that breaks one is refused. Left out while there are
    /// none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<crate::r286_joins::JoinRule>>", optional)
    )]
    pub joins: Vec<crate::r286_joins::JoinRule>,
    /// Groups of defenders the player must attack with at least one creature each (CR 508.1d: "each opponent must
    /// attack with at least one creature"); an empty group is any defender. Only a group some creature can attack for
    /// nothing is listed; a declaration with no attacker at one is refused. Left out while there are none (boxed, so the decision stays small).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Vec<AttackTarget>>>", optional))]
    pub at_least_one: Option<Box<Vec<Vec<AttackTarget>>>>,
    /// Under shared team turns, what the player's teammates chose before them and why the team's last choice was
    /// refused; the options are the player's own creatures. Left out for a player who declares alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub party: Option<Box<PartyAttack>>,
}

/// A teammate's part in a shared declaration of attackers (CR 805): what the others chose so far.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PartyAttack {
    /// The attacks the teammates who chose before chose, each with its controller.
    pub declared: Vec<(PlayerId, ObjectId, AttackTarget)>,
    /// Why the team's previous choice was refused, when it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub refused: Option<String>,
}

impl AttackOptions {
    /// The declaration that does only what the rules require: each creature that must attack, at the first defender
    /// it may attack for nothing that has room; no more of them than the limits let attack.
    pub fn required_attack(&self) -> Vec<(ObjectId, AttackTarget)> {
        let first: Vec<(ObjectId, AttackTarget)> = self
            .attackers
            .iter()
            .filter(|option| self.required.contains(&option.object))
            .filter_map(|option| option.free_defender().map(|first| (option.object, first)))
            .collect();
        self.w8a_capped(&self.r5502_with_one(first))
    }

    /// What the declaration costs, each attacker for the defender it attacks (CR 508.1h).
    pub fn cost_of(&self, attackers: &[(ObjectId, AttackTarget)]) -> ManaCost {
        let symbols = attackers
            .iter()
            .filter_map(|(object, target)| {
                let option = self
                    .attackers
                    .iter()
                    .find(|option| option.object == *object)?;
                option
                    .tax
                    .iter()
                    .find(|(taxed, _)| taxed == target)
                    .map(|(_, cost)| cost.symbols().to_vec())
            })
            .flatten();
        ManaCost::from_symbols(symbols)
    }
}

/// One creature that may block and the attackers it may block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BlockerOption {
    /// The potential blocker.
    pub object: ObjectId,
    /// Attackers it may block.
    pub can_block: Vec<ObjectId>,
    /// How many of them it may block beyond the first ("can block an additional creature each combat"): the
    /// declaration names it once for each. Left out while it is 0.
    #[serde(default, skip_serializing_if = "w14c_is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<usize>", optional))]
    pub extra: usize,
    /// The attackers among `can_block` a rule names for it (provoke, "all creatures able to block it"), when it may block
    /// others beside them: what `required` asks of it is a block of each of these. Left out when any block will do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub named: Vec<ObjectId>,
}

impl BlockerOption {
    /// The attackers whose block meets what a rule asks of the creature: those named for it, else every one offered.
    pub fn owed(&self) -> &[ObjectId] {
        if self.named.is_empty() {
            &self.can_block
        } else {
            &self.named
        }
    }
}

/// Whether a count is 0, so it is left out of the wire form.
// serde's `skip_serializing_if` hands out a reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn w14c_is_zero(count: &usize) -> bool {
    *count == 0
}

/// Legal blockers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BlockOptions {
    /// Every creature that may block; choosing none is always legal.
    pub blockers: Vec<BlockerOption>,
    /// The fewest creatures that may block an attacker together, for each attacker that needs more than one
    /// (menace): it is blocked by that many or by none. Left out while no attacker needs several.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<(ObjectId, usize)>>", optional))]
    pub min_blockers: Vec<(ObjectId, usize)>,
    /// The most creatures that may block an attacker together, for each attacker that is limited ("can't be blocked
    /// by more than one creature"). Left out while no attacker is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<(ObjectId, usize)>>", optional))]
    pub max_blockers: Vec<(ObjectId, usize)>,
    /// The creatures among `blockers` that a rule requires to block (CR 509.1c); the declaration names each of them,
    /// together with the creatures an attacker that needs several blockers must have. A creature listed several times must
    /// block that many attackers if able ("blocks each attacking creature this turn if able"). Left out while there are
    /// none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub required: Vec<ObjectId>,
    /// The attackers a rule requires some creature to block (CR 509.1c: "must be blocked if able"); the declaration blocks
    /// each of them unless every creature that could is busy with a requirement of its own. An attacker listed several
    /// times must be blocked by that many creatures if able ("must be blocked by two or more creatures if able"). Left out
    /// while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub must_be_blocked: Vec<ObjectId>,
    /// The attackers a rule requires a creature of a kind to block (CR 509.1c: "must be blocked by an Eldrazi if able"),
    /// each with the creatures offered that are of that kind and could block it; the declaration has one of them block it
    /// unless none could. Left out while there are none (boxed, so the decision stays small).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<(ObjectId, Vec<ObjectId>)>>", optional)
    )]
    pub must_be_blocked_by: Option<Box<BlockersOfKind>>,
    /// The most creatures that may block together (CR 509.1b: "no more than one creature can block each combat"). Left
    /// out while no rule limits the declaration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub most: Option<usize>,
    /// The creatures among `blockers` that can't block unless another creature blocks too; a declaration with one of them
    /// as the only blocker is refused. Left out while there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub cant_alone: Vec<ObjectId>,
    /// The creatures among `blockers` that take part only beside enough others of a kind, or only alone, each with
    /// the creatures that count (CR 508.1c, 509.1b); a declaration that breaks one is refused. Left out while there are
    /// none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<crate::r286_joins::JoinRule>>", optional)
    )]
    pub joins: Vec<crate::r286_joins::JoinRule>,
}

impl BlockOptions {
    /// How many creatures must block `attacker` together if any do.
    pub fn needed_for(&self, attacker: ObjectId) -> usize {
        self.min_blockers
            .iter()
            .find(|(menaced, _)| *menaced == attacker)
            .map_or(1, |(_, needed)| *needed)
    }

    /// How many creatures may block `attacker` together at most.
    pub fn limit_for(&self, attacker: ObjectId) -> usize {
        self.max_blockers
            .iter()
            .find(|(limited, _)| *limited == attacker)
            .map_or(usize::MAX, |(_, most)| *most)
    }

    /// The declaration that does only what the rules require: each creature that must block, at an attacker that
    /// is blocked already or needs one blocker if there is one, and free creatures to join an attacker that needs
    /// several. It is legal unless the free creatures run out.
    pub fn required_blocks(&self) -> Vec<(ObjectId, ObjectId)> {
        let mut blocks: Vec<(ObjectId, ObjectId)> = Vec::new();
        for option in self
            .blockers
            .iter()
            .filter(|option| self.required.contains(&option.object))
        {
            let room = |attacker: &ObjectId| {
                blocks.iter().filter(|(_, held)| held == attacker).count()
                    < self.limit_for(*attacker)
            };
            let easy = option.owed().iter().copied().find(|attacker| {
                room(attacker)
                    && (self.needed_for(*attacker) <= 1
                        || blocks.iter().any(|(_, held)| held == attacker))
            });
            let any = || option.owed().iter().copied().find(room);
            if let Some(attacker) = easy.or_else(any) {
                blocks.push((option.object, attacker));
            }
        }
        self.serve_must_be_blocked(&mut blocks);
        self.r5502_serve(&mut blocks);
        self.r6001_serve(&mut blocks);
        let mut attackers: Vec<ObjectId> = Vec::new();
        for (_, attacker) in &blocks {
            if !attackers.contains(attacker) {
                attackers.push(*attacker);
            }
        }
        for attacker in attackers {
            while blocks.iter().filter(|(_, held)| *held == attacker).count()
                < self.needed_for(attacker)
            {
                let free = self.blockers.iter().find(|option| {
                    option.can_block.contains(&attacker)
                        && !blocks.iter().any(|(blocker, _)| *blocker == option.object)
                });
                match free {
                    Some(option) => blocks.push((option.object, attacker)),
                    None => break,
                }
            }
        }
        self.clread22_all_blocks(self.w8a_capped(&blocks))
    }

    /// Whether `blocker`, which the declaration `blocks` leaves out, could be added to it without breaking a rule: it
    /// could block an attacker that is blocked already or needs one blocker, or one that needs several and has
    /// creatures free to join it.
    pub fn could_join(&self, blocker: ObjectId, blocks: &[(ObjectId, ObjectId)]) -> bool {
        let Some(option) = self.blockers.iter().find(|option| option.object == blocker) else {
            return false;
        };
        option.owed().iter().any(|attacker| {
            let held = blocks.iter().filter(|(_, at)| at == attacker).count();
            if held >= self.limit_for(*attacker) {
                return false;
            }
            let needed = self.needed_for(*attacker);
            let blocking = crate::w14c_block_capacity::w14c_distinct_blockers(blocks).len();
            let room = |more: usize| self.most.is_none_or(|most| blocking + more <= most);
            if held > 0 || needed <= 1 {
                return room(1);
            }
            let free = self
                .blockers
                .iter()
                .filter(|other| {
                    other.object != blocker
                        && other.can_block.contains(attacker)
                        && !blocks.iter().any(|(held, _)| *held == other.object)
                })
                .count();
            free + 1 >= needed && room(needed)
        })
    }
}

/// An attacker that must divide its damage among blockers and, with trample, the player or planeswalker it attacks.
///
/// The answer lists the share of each blocker. Without `excess` the shares add up to `power`. With it they
/// add up to at most `power` and what is left goes to `excess`, which takes damage only when every blocker has
/// at least its `lethal` damage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DamageOptions {
    /// The attacking creature.
    pub attacker: ObjectId,
    /// Damage to divide.
    pub power: u32,
    /// The blockers that may receive damage.
    pub blockers: Vec<ObjectId>,
    /// With trample, the player or planeswalker the attacker attacks, which takes the damage not given to a blocker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub excess: Option<DamageTarget>,
    /// Damage that is lethal to each blocker, in the order of `blockers`: what its toughness leaves after the
    /// damage marked, and at most 1 from a source with deathtouch.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<u32>>", optional))]
    pub lethal: Vec<u32>,
    /// Whether the attacker's controller may instead assign all of the damage to the player or planeswalker attacked as
    /// though the attacker were not blocked (CR 510.1c): answered by giving no damage to any blocker.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub unblocked: bool,
    /// Offered objects that take all of the damage or none of it: a creature an unblocked attacker may assign its damage
    /// to instead (CR 510.1a), or the planeswalker attacked beside the players and creatures of a wider division.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub whole: Vec<ObjectId>,
}

/// Options for the cleanup discard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DiscardOptions {
    /// Cards in hand to choose from.
    pub hand: Vec<ObjectId>,
    /// Exactly this many must be chosen.
    pub count: usize,
}

/// Keep or mulligan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum MulliganChoice {
    /// Keep this hand.
    Keep,
    /// Shuffle it away and draw a new one.
    Mulligan,
    /// Exile the whole hand and draw that many cards, by the ability of this card in it (Serum Powder, CR 103.5): the same
    /// decision is asked of the new hand, and no mulligan is taken.
    R115ExileHand(ObjectId),
}

/// What a player does with priority.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum PriorityAction {
    /// Pass priority.
    Pass,
    /// Play this land from hand.
    PlayLand(ObjectId),
    /// Play this land from hand as the face of a card with several faces at this position (CR 712.12).
    PlayLandFace(ObjectId, u8),
    /// Start casting this spell from hand (leads to a payment decision).
    CastSpell(ObjectId),
    /// Activate this mana ability.
    ActivateMana(ManaSource),
    /// Activate this ability, which is not a mana ability (leads to its announcement and costs).
    Activate(AbilityRef),
    /// Suspend this card from the hand (CR 702.62, a special action): pay its suspend cost and exile it with time counters.
    Suspend(ObjectId),
    /// Foretell this card from the hand (CR 702.143, a special action): pay {2} and exile it face down.
    Foretell(ObjectId),
    /// Plot this card from the hand (CR 702.170, a special action at sorcery timing): pay its plot cost and exile it face up.
    Plot(ObjectId),
    /// Discard this card from the hand (Circling Vultures: "You may discard this card any time you could cast an instant",
    /// a special action, CR 116.2).
    R120Discard(ObjectId),
    /// Turn this face-down permanent face up (CR 702.37e, a special action): pay its morph, megamorph or disguise cost.
    TurnFaceUp(ObjectId),
    /// Cast a copy of the spell face of this prepared permanent (it must be offered in `PriorityOptions.faces`): the copy is made and the
    /// cast is announced and paid like any spell, at the timing of the face; the permanent is unprepared as the spell is cast.
    CastPrepared(ObjectId),
    /// Put the companion into the hand (CR 702.139, a special action): pay {3}, once a game.
    BringCompanion,
    /// Unlock this locked door of this Room (CR 709.5e, a special action): pay the door's mana cost.
    UnlockDoor(ObjectId, u8),
    /// End this effect (CR 116.2c, a special action): pay what it names (it must be offered in `PriorityOptions.endable`).
    EndEffect(EffectId),
    /// Ignore the effects of this source until end of turn (a special action): pay what it names (it must be offered in
    /// `PriorityOptions.ignorable`).
    IgnoreEffect(ObjectId),
    /// Pay to do what this rule effect says (a special action, CR 116.2): it must be offered in
    /// `PriorityOptions.r114_payable`.
    R114PayToDo(EffectId),
    /// Undo the mana ability this source was activated for, while its mana is unspent and it affected nothing else (it
    /// must be offered in `PriorityOptions.undo_mana` with no refusal): the log is cut back to before it (`mana_undo.rs`).
    UndoMana(ObjectId),
    /// Do something by hand for a card the engine does not run: a zone move, counters, life, a token and the like. Legal at
    /// any priority, checked against the state (`manual.rs`).
    Manual(ManualAction),
}

/// How to pay for a spell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum PayChoice {
    /// Let the engine pick a valid payment: mana if it can, life only when it must.
    Auto,
    /// Pay exactly this, life included.
    Manual(Payment),
    /// Pay these parts (mana and life) and let the engine pay the rest of the cost.
    Complete(Payment),
    /// Abandon the cast (when `can_cancel`): the spell stays where it was, nothing is logged.
    Cancel,
    /// Activate this mana ability of `PayOptions.announced` now (CR 601.2g); the payment is asked again once it resolved.
    Activate(AbilityRef),
}

/// A player's answer to the pending decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Answer {
    /// Keep or mulligan.
    Mulligan(MulliganChoice),
    /// Cards to bottom.
    BottomCards(Vec<ObjectId>),
    /// A priority action.
    Priority(PriorityAction),
    /// A payment choice.
    PayMana(PayChoice),
    /// Attackers and what each attacks; empty means no attack.
    DeclareAttackers(Vec<(ObjectId, AttackTarget)>),
    /// Attackers and what each attacks, the creatures among them exerted as they attack (CR 701.43) and the bands they
    /// form (CR 702.22c).
    DeclareExerting {
        /// Attackers and what each attacks.
        attackers: Vec<(ObjectId, AttackTarget)>,
        /// The attackers exerted, each offered with `AttackerOption::exert`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
        exert: Vec<ObjectId>,
        /// The bands, each of at least two attackers that attack the same player, planeswalker or battle; one with banding
        /// or "bands with other" is offered with `AttackerOption::banding`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Vec<ObjectId>>>", optional))]
        bands: Vec<Vec<ObjectId>>,
        /// The creatures attackers enlist as they attack (CR 702.154a), each (attacker, creature tapped) offered with
        /// `AttackerOption::r114_enlist`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Vec<(ObjectId, ObjectId)>>", optional))]
        r114_enlist: Vec<(ObjectId, ObjectId)>,
    },
    /// Pairs of (blocker, attacker blocked); empty means no blocks.
    DeclareBlockers(Vec<(ObjectId, ObjectId)>),
    /// Damage per blocker.
    AssignDamage(Vec<(ObjectId, u32)>),
    /// Cards to discard.
    Discard(Vec<ObjectId>),
    /// The targets of the specification asked about, or backing out of the cast.
    ChooseTargets(TargetChoice),
    /// The modes chosen.
    ChooseMode(ModeChoice),
    /// The number chosen.
    ChooseNumber(NumberChoice),
    /// The card name.
    ChooseName(NameChoice),
    /// How the amount is divided.
    DivideAmount(DivideChoice),
    /// Answer to `RemoveCounters`.
    RemoveCounters(CountersChoice),
    /// The cards chosen.
    ChooseCards(CardsChoice),
    /// The cards in the order chosen.
    OrderCards(OrderChoice),
    /// The cards split into a top pile and a bottom pile, each in order.
    Scry(ScryChoice),
    /// Yes or no.
    YesNo(YesNoChoice),
    /// The option chosen.
    ChooseOption(OptionChoice),
    /// The optional costs chosen.
    ChooseCosts(CostsChoice),
    /// The order of the triggers.
    OrderTriggers(TriggersChoice),
    /// The replacement effect applied first.
    ChooseReplacement(ReplacementChoice),
    /// The answer to a loop offer.
    Loop(crate::loops::LoopAnswer),
    /// The dice chosen, by position in the roll.
    R706ChooseDice(Vec<usize>),
    /// The piles, one for each attacker offered, in that order.
    R509BlockPiles(Vec<Vec<ObjectId>>),
    /// Each creature offered with the sector it is assigned to.
    P170aAssignSectors(Vec<(ObjectId, crate::p170a_sectors::Sector)>),
    /// Back out of the spell or ability being announced at a step that allows it (`DecisionKind::can_undo`): nothing
    /// is paid or moved until the payment, so the card stays where it was and no mana is spent (CR 601.2, 727.1).
    Undo,
    /// One answer to several questions of a resolution that belong together (`Engine::as_one`): the answer to each, in
    /// their order, as if each had been asked alone.
    AsOne(Vec<Answer>),
    /// Go back in the spell or ability being announced: its first `n` answers (`AnnouncedStep.back`) are given again
    /// against the state of now and the next question is asked, with nothing chosen. Legal where `Undo` is, for the seat
    /// that announces, up to the last answer something random or hidden or another seat's choice came after.
    Back(u32),
}

impl Answer {
    /// Short name used in error messages, matching [`DecisionKind::name`].
    pub const fn name(&self) -> &'static str {
        match self {
            Answer::Mulligan(_) => "mulligan",
            Answer::BottomCards(_) => "bottom-cards",
            Answer::Priority(_) => "priority",
            Answer::PayMana(_) => "pay-mana",
            Answer::DeclareAttackers(_) | Answer::DeclareExerting { .. } => "declare-attackers",
            Answer::DeclareBlockers(_) => "declare-blockers",
            Answer::AssignDamage(_) => "assign-damage",
            Answer::Discard(_) => "discard",
            Answer::ChooseTargets(_) => "choose-targets",
            Answer::ChooseMode(_) => "choose-mode",
            Answer::ChooseNumber(_) => "choose-number",
            Answer::ChooseName(_) => "choose-name",
            Answer::DivideAmount(_) => "divide-amount",
            Answer::RemoveCounters(_) => "remove-counters",
            Answer::ChooseCards(_) => "choose-cards",
            Answer::OrderCards(_) => "order-cards",
            Answer::Scry(_) => "scry",
            Answer::YesNo(_) => "yes-no",
            Answer::ChooseOption(_) => "choose-option",
            Answer::ChooseCosts(_) => "choose-costs",
            Answer::OrderTriggers(_) => "order-triggers",
            Answer::ChooseReplacement(_) => "choose-replacement",
            Answer::Loop(_) => "loop",
            Answer::R706ChooseDice(_) => "r706-choose-dice",
            Answer::R509BlockPiles(_) => "r509-block-piles",
            Answer::P170aAssignSectors(_) => "p170a-assign-sectors",
            Answer::Undo => "undo",
            Answer::AsOne(_) => "as-one",
            Answer::Back(_) => "back",
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the declaration that does only what the rules require attacks with each creature that must, at the first defender it may attack, and blocks with each creature that must, at an attacker that is blocked already or needs one blocker if there is one and with free creatures to join an attacker that needs several; a creature left out of a declaration could join it exactly when some attacker it can block is blocked already, needs one blocker or has enough free creatures to join.
    use rstest::rstest;

    use super::*;
    use crate::combat::AttackTarget;

    fn id(n: u64) -> ObjectId {
        ObjectId(n)
    }

    /// Blockers as (creature, attackers it can block), the attackers that need several as (attacker, fewest), and the
    /// creatures a rule requires.
    fn blocking(
        blockers: &[(u64, &[u64])],
        menace: &[(u64, usize)],
        required: &[u64],
    ) -> BlockOptions {
        BlockOptions {
            most: None,
            blockers: blockers
                .iter()
                .map(|(object, can_block)| BlockerOption {
                    object: id(*object),
                    can_block: can_block.iter().map(|attacker| id(*attacker)).collect(),
                    extra: 0,
                    named: Vec::new(),
                })
                .collect(),
            must_be_blocked: Vec::new(),
            must_be_blocked_by: None,
            cant_alone: Vec::new(),
            joins: Vec::new(),
            min_blockers: menace.iter().map(|(a, n)| (id(*a), *n)).collect(),
            max_blockers: Vec::new(),
            required: required.iter().map(|object| id(*object)).collect(),
        }
    }

    fn pairs(blocks: &[(u64, u64)]) -> Vec<(ObjectId, ObjectId)> {
        blocks.iter().map(|(b, a)| (id(*b), id(*a))).collect()
    }

    #[rstest]
    #[case::nothing_is_required(&[(1, &[10][..])], &[], &[], &[])]
    #[case::one_blocker_one_attacker(&[(1, &[10][..])], &[], &[1], &[(1, 10)])]
    #[case::the_first_attacker_that_needs_one(&[(1, &[10, 11][..])], &[(10, 2)], &[1], &[(1, 11)])]
    #[case::an_attacker_blocked_already(&[(1, &[10][..]), (2, &[10, 11][..])], &[(10, 2)], &[1, 2], &[(1, 10), (2, 10)])]
    #[case::a_free_creature_joins_a_menace_attacker(&[(1, &[10][..]), (2, &[10][..])], &[(10, 2)], &[1], &[(1, 10), (2, 10)])]
    #[case::two_required_meet_on_one(&[(1, &[10][..]), (2, &[10][..])], &[(10, 2)], &[1, 2], &[(1, 10), (2, 10)])]
    #[case::too_few_free_creatures(&[(1, &[10][..])], &[(10, 2)], &[1], &[(1, 10)])]
    fn the_required_blocks_are_the_least_the_rules_ask(
        #[case] blockers: &[(u64, &[u64])],
        #[case] menace: &[(u64, usize)],
        #[case] required: &[u64],
        #[case] expected: &[(u64, u64)],
    ) {
        let options = blocking(blockers, menace, required);
        assert_eq!(options.required_blocks(), pairs(expected));
    }

    #[rstest]
    #[case::an_attacker_that_needs_one(&[(1, &[10][..])], &[], &[], true)]
    #[case::an_attacker_blocked_already(&[(1, &[10][..]), (2, &[10][..])], &[(10, 2)], &[(2, 10), (3, 10)], true)]
    #[case::a_menace_attacker_with_a_free_creature(&[(1, &[10][..]), (2, &[10][..])], &[(10, 2)], &[], true)]
    #[case::a_menace_attacker_with_no_free_creature(&[(1, &[10][..]), (2, &[10][..])], &[(10, 2)], &[(2, 11)], false)]
    #[case::a_menace_attacker_alone(&[(1, &[10][..])], &[(10, 2)], &[], false)]
    fn a_creature_left_out_could_join_when_an_attacker_it_can_block_can_take_it(
        #[case] blockers: &[(u64, &[u64])],
        #[case] menace: &[(u64, usize)],
        #[case] blocks: &[(u64, u64)],
        #[case] could: bool,
    ) {
        let options = blocking(blockers, menace, &[1]);
        assert_eq!(options.could_join(id(1), &pairs(blocks)), could);
    }

    /// `blocking` with attackers that may be blocked by so many creatures at most.
    fn limited(blockers: &[(u64, &[u64])], max: &[(u64, usize)], required: &[u64]) -> BlockOptions {
        BlockOptions {
            most: None,
            max_blockers: max.iter().map(|(a, n)| (id(*a), *n)).collect(),
            ..blocking(blockers, &[], required)
        }
    }

    #[rstest]
    #[case::an_attacker_with_no_limit(&[], 10, usize::MAX)]
    #[case::one_at_most(&[(10, 1)], 10, 1)]
    #[case::another_attacker_is_not_limited(&[(10, 1)], 11, usize::MAX)]
    fn the_limit_of_an_attacker_is_its_entry_or_none(
        #[case] max: &[(u64, usize)],
        #[case] attacker: u64,
        #[case] limit: usize,
    ) {
        let options = limited(&[(1, &[10, 11][..])], max, &[]);
        assert_eq!(options.limit_for(id(attacker)), limit);
    }

    #[rstest]
    #[case::the_attacker_is_blocked_already(&[(2, 10)], false)]
    #[case::the_attacker_is_not_blocked(&[], true)]
    #[case::the_other_attacker_is_blocked(&[(2, 11)], true)]
    fn a_creature_cannot_join_an_attacker_that_has_its_blockers(
        #[case] blocks: &[(u64, u64)],
        #[case] could: bool,
    ) {
        let options = limited(&[(1, &[10][..]), (2, &[10, 11][..])], &[(10, 1)], &[]);
        assert_eq!(options.could_join(id(1), &pairs(blocks)), could);
    }

    #[rstest]
    #[case::the_second_creature_goes_elsewhere(&[(1, &[10][..]), (2, &[10, 11][..])], &[(10, 1)], &[1, 2], &[(1, 10), (2, 11)])]
    #[case::the_second_creature_has_no_place(&[(1, &[10][..]), (2, &[10][..])], &[(10, 1)], &[1, 2], &[(1, 10)])]
    #[case::an_attacker_with_room(&[(1, &[10][..]), (2, &[10][..])], &[(10, 2)], &[1, 2], &[(1, 10), (2, 10)])]
    fn the_required_blocks_keep_to_the_limits(
        #[case] blockers: &[(u64, &[u64])],
        #[case] max: &[(u64, usize)],
        #[case] required: &[u64],
        #[case] expected: &[(u64, u64)],
    ) {
        let options = limited(blockers, max, required);
        assert_eq!(options.required_blocks(), pairs(expected));
    }

    /// Creature 1 blocks only beside `others` of `among`, and attacker 10 must be blocked if able: a creature that can't
    /// block without breaking its restriction owes no block, and some declaration is always legal (CR 509.1c).
    #[rstest]
    #[case::no_other_creature(&[(1, &[10][..])], 1, &[], &[], None, false)]
    #[case::the_other_may_not_count(&[(1, &[10][..]), (2, &[11][..])], 1, &[], &[], None, false)]
    #[case::the_other_blocks_elsewhere(&[(1, &[10][..]), (2, &[11][..])], 1, &[2], &[], None, true)]
    #[case::the_other_blocks_beside_it(&[(1, &[10][..]), (2, &[10][..])], 1, &[2], &[], None, true)]
    #[case::one_of_two_needed(&[(1, &[10][..]), (2, &[11][..])], 2, &[2], &[], None, false)]
    #[case::two_of_two_needed(&[(1, &[10][..]), (2, &[11][..]), (3, &[11][..])], 2, &[2, 3], &[], None, true)]
    #[case::the_other_faces_menace_alone(&[(1, &[10][..]), (2, &[11][..])], 1, &[2], &[(11, 2)], None, false)]
    #[case::one_creature_may_block(&[(1, &[10][..]), (2, &[11][..])], 1, &[2], &[], Some(1), false)]
    fn a_creature_that_blocks_only_beside_others_owes_a_block_when_they_can_join_it(
        #[case] blockers: &[(u64, &[u64])],
        #[case] others: u32,
        #[case] among: &[u64],
        #[case] menace: &[(u64, usize)],
        #[case] most: Option<usize>,
        #[case] owed: bool,
    ) {
        let options = BlockOptions {
            must_be_blocked: vec![id(10)],
            most,
            joins: vec![crate::r286_joins::JoinRule {
                object: id(1),
                at_least: others,
                among: among.iter().map(|other| id(*other)).collect(),
                alone: false,
            }],
            ..blocking(blockers, menace, &[])
        };
        // Creature 2 blocks attacker 10 for the requirement where it can; without it only creature 1 could.
        let alone = blockers
            .iter()
            .filter(|(object, _)| *object != 1)
            .all(|(_, can_block)| !can_block.contains(&10));
        if alone {
            assert_eq!(options.accepts(&[]), !owed);
        }
        let given = options.legal_blocks();
        assert!(options.accepts(&given), "{given:?}");
        assert_eq!(given.iter().any(|(_, attacker)| *attacker == id(10)), owed);
    }

    #[test]
    fn a_creature_that_is_not_offered_cannot_join() {
        let options = blocking(&[(2, &[10][..])], &[], &[]);
        assert!(!options.could_join(id(1), &[]));
    }

    #[test]
    fn the_required_attack_names_each_required_creature_at_its_first_defender() {
        let attack = |object: u64, defenders: &[u64]| {
            AttackerOption::free(
                id(object),
                defenders
                    .iter()
                    .map(|player| AttackTarget::Player(PlayerId(*player)))
                    .collect(),
            )
        };
        let options = AttackOptions {
            most: None,
            most_at: Vec::new(),
            cant_alone: Vec::new(),
            joins: Vec::new(),
            at_least_one: None,
            party: None,
            attackers: vec![attack(1, &[2, 3]), attack(2, &[3]), attack(3, &[])],
            required: vec![id(1), id(3)],
            mana: 0,
        };
        assert_eq!(
            options.required_attack(),
            [(id(1), AttackTarget::Player(PlayerId(2)))],
            "a creature with no defender cannot be declared"
        );
    }

    #[test]
    fn the_new_fields_are_left_out_of_the_json_while_empty() {
        let plain = AttackOptions {
            most: None,
            most_at: Vec::new(),
            cant_alone: Vec::new(),
            joins: Vec::new(),
            at_least_one: None,
            party: None,
            attackers: Vec::new(),
            required: Vec::new(),
            mana: 0,
        };
        assert_eq!(
            serde_json::to_string(&plain).unwrap(),
            r#"{"attackers":[]}"#
        );
        let blocks = blocking(&[], &[], &[]);
        assert_eq!(
            serde_json::to_string(&blocks).unwrap(),
            r#"{"blockers":[]}"#
        );
        let required = AttackOptions {
            most: None,
            required: vec![id(4)],
            ..plain
        };
        assert_eq!(
            serde_json::to_string(&required).unwrap(),
            r#"{"attackers":[],"required":[4]}"#
        );
    }
}
