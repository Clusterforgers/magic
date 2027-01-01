//! Error types returned by the engine.

use mtg_core::color::Color;
use mtg_core::house::HouseRuleError;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;
use thiserror::Error;

use crate::format::DeckError;
use crate::mana::ManaSource;

/// Anything that can go wrong while driving a game.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EngineError {
    /// The game is over, so no answer is expected.
    #[error("the game is over; no decision is pending")]
    NoDecision,
    /// The seat does not exist or has already left the game.
    #[error("{0:?} is not in the game")]
    NotInGame(PlayerId),
    /// The game setup is not playable.
    #[error("invalid game setup: {0}")]
    Setup(#[from] SetupError),
    /// The answer is not one of the offered options; state was not changed.
    #[error("illegal answer: {0}")]
    Illegal(#[from] IllegalAnswer),
    /// An event does not apply to the state it was folded onto (a bug or a corrupt log).
    #[error("event does not apply: {0}")]
    InvalidEvent(String),
    /// The engine looped without reaching a decision or the end of the game.
    #[error("no progress after {0} internal steps")]
    Stalled(usize),
    /// A spell or ability could not be run: it uses something the engine does not play, or its data is wrong.
    #[error("cannot resolve: {0}")]
    Resolution(String),
    /// An effect would make or do more than a game holds ([`crate::bound`]).
    #[error("{0}")]
    TooMany(crate::bound::TooMany),
    /// The answer set off more events than one may ([`crate::bound::MAX_EVENTS_AT_ONCE`]); nothing changed.
    #[error("one answer set off {0} events and was not done")]
    TooLong(usize),
    /// The last action cannot be taken back; nothing changed.
    #[error("cannot take back: {0}")]
    TakeBack(#[from] crate::take_back::TakeBackRefusal),
    /// The player cannot go back a step; nothing changed.
    #[error("cannot go back: {0}")]
    GoBack(#[from] crate::go_back::GoBackRefusal),
}

/// Why an answer could not be previewed with [`Engine::preview_forecast`](crate::engine::Engine::preview_forecast).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PreviewError {
    /// The game is over, so no decision is pending.
    #[error("the game is over; no decision is pending")]
    NoDecision,
    /// The pending decision belongs to another seat.
    #[error("the pending decision is not {0:?}'s")]
    NotYourDecision(PlayerId),
    /// The pending decision (named here) has no combat outcome to forecast.
    #[error("a {0} decision has no combat outcome to preview")]
    NotPreviewable(&'static str),
    /// The real answer would be refused for this reason, so there is nothing to forecast.
    #[error("illegal answer: {0}")]
    Illegal(#[from] IllegalAnswer),
    /// The answer declares no attacker, so there is no combat to forecast.
    #[error("no attacker would be declared, so there is no combat to forecast")]
    NoCombat,
    /// The scratch copy of the game would not take the answer's events (a bug or a corrupt state).
    #[error("the answer could not be tried on a copy of the game: {0}")]
    Engine(EngineError),
}

/// Why a [`GameSetup`](crate::setup::GameSetup) was rejected.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SetupError {
    /// Fewer than two players.
    #[error("a game needs at least two players, got {0}")]
    TooFewPlayers(usize),
    /// A player's deck failed the format's validation.
    #[error("player {player:?} has an invalid deck: {source}")]
    InvalidDeck {
        /// Owner of the deck.
        player: PlayerId,
        /// The validation failure.
        source: DeckError,
    },
    /// A player's companion failed the format's validation.
    #[error("player {player:?} has an invalid companion: {source}")]
    InvalidCompanion {
        /// Owner of the companion.
        player: PlayerId,
        /// The validation failure.
        source: DeckError,
    },
    /// A seat starts with commanders in a format that has no command zone.
    #[error("seat {seat} starts with commanders but the format has no command zone")]
    NoCommandZone {
        /// The first seat that names commanders.
        seat: usize,
    },
    /// A house rule is outside the range its rule allows.
    #[error("invalid house rule: {0}")]
    HouseRules(#[from] HouseRuleError),
    /// The requested starting turn or active player does not exist.
    #[error("invalid starting point: {0}")]
    InvalidStart(&'static str),
    /// A starting permanent is attached to itself or to a place that holds no starting permanent.
    #[error(
        "the permanent at place {index} of seat {seat} is attached to nothing it can be attached to"
    )]
    BadAttachment {
        /// The seat whose battlefield lists it.
        seat: usize,
        /// Its place there.
        index: usize,
    },
    /// A starting permanent is paired with itself, with a place that holds no starting permanent, or with one that does not name it back.
    #[error(
        "the permanent at place {index} of seat {seat} is paired with nothing it can be paired with"
    )]
    BadPairing {
        /// The seat whose battlefield lists it.
        seat: usize,
        /// Its place there.
        index: usize,
    },
}

/// Why a mana payment was rejected.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PaymentError {
    /// A tap named a source that is not an available mana ability.
    #[error("{0:?} is not an available mana source")]
    UnknownSource(ManaSource),
    /// The same source was tapped twice.
    #[error("{0:?} was tapped twice")]
    DuplicateSource(ManaSource),
    /// Two abilities of one permanent were used, which would tap it twice.
    #[error("{0:?} would be tapped twice")]
    ObjectTappedTwice(ObjectId),
    /// A tap named a permanent that is already tapped.
    #[error("{0:?} is already tapped")]
    AlreadyTapped(ObjectId),
    /// The sources of the payment cannot all take what their costs take (a creature to tap, a Goblin to sacrifice).
    #[error("the sources of the payment cannot take what their costs take")]
    CannotTake,
    /// More floating mana was spent than is in the pool.
    #[error("not enough {0:?} mana in the pool")]
    PoolShortfall(ManaType),
    /// Restricted mana was spent on something its restriction does not allow.
    #[error("{0:?} mana may not be spent on this")]
    Restricted(ManaType),
    /// The payment produces more or less mana than the cost.
    #[error("payment provides {got} mana but the cost is {needed}")]
    WrongTotal {
        /// Mana value of the cost.
        needed: u32,
        /// Mana the payment would produce.
        got: u32,
    },
    /// The cost needs more mana from snow sources than the payment spends.
    #[error("the cost needs more mana from snow sources")]
    MissingSnow,
    /// A colored or colorless requirement is not covered.
    #[error("the cost needs more {0:?} mana")]
    MissingMana(ManaType),
    /// The mana chosen so far cannot all go toward the cost, so no completion exists.
    #[error("the chosen mana would be wasted")]
    Wasted,
    /// A source whose mana cost cannot be paid from the mana in the pool when it is used.
    #[error("the mana cost of {0:?} cannot be paid from the mana made before it")]
    CostUnpayable(ManaSource),
    /// What is left cannot pay the rest of the cost.
    #[error("the rest of the cost cannot be paid from the remaining mana")]
    CannotComplete,
    /// The life paid is not an amount the cost takes: 2 for each Phyrexian symbol, no more.
    #[error(
        "paying {paid} life does not fit the cost (2 for each Phyrexian symbol, {most} at most)"
    )]
    BadLife {
        /// Life the payment pays.
        paid: u32,
        /// The most the cost could take.
        most: u32,
    },
    /// The payer has less life than the payment takes (CR 119.4).
    #[error("cannot pay {paid} life with a life total of {have}")]
    NotEnoughLife {
        /// Life the payment pays.
        paid: u32,
        /// The payer's life total.
        have: i32,
    },
    /// The payer holds less energy than the sources the payment taps pay.
    #[error("cannot pay {paid} energy with {have} held")]
    NotEnoughEnergy {
        /// Energy the payment pays.
        paid: u32,
        /// The energy the payer holds for it.
        have: u32,
    },
    /// A creature, artifact or card was named as help (convoke, improvise, delve) that is not among the ones offered.
    #[error("{0:?} is not offered to help pay")]
    NotOffered(ObjectId),
    /// A creature, artifact or card was named twice as help.
    #[error("{0:?} helps pay twice")]
    HelpedTwice(ObjectId),
    /// A creature was named to pay for mana of a colour it is not.
    #[error("{creature:?} is not {color:?}")]
    WrongColor {
        /// The creature tapped.
        creature: ObjectId,
        /// The colour it was named for.
        color: Color,
    },
    /// A card named to delve is not in the payer's graveyard.
    #[error("{0:?} is not in the graveyard")]
    NotInGraveyard(ObjectId),
    /// The creatures, artifacts and cards named pay for more than the cost asks.
    #[error("the creatures and cards named pay for more than the cost asks")]
    HelpedTooMuch,
}

/// Why an answer was rejected.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IllegalAnswer {
    /// The answer is for a different kind of decision.
    #[error("expected a {expected} answer but got {got}")]
    WrongKind {
        /// Kind the pending decision needs.
        expected: &'static str,
        /// Kind that was supplied.
        got: &'static str,
    },
    /// The chosen item is not among the offered options.
    #[error("{0} is not among the legal options")]
    NotOffered(&'static str),
    /// The choice adds a cost that its player cannot pay with the rest of the cost.
    #[error("{0} cannot be paid for with the rest of the cost")]
    Unaffordable(&'static str),
    /// An item was chosen more than once.
    #[error("{0} was chosen more than once")]
    Duplicate(&'static str),
    /// A rule requires an item that the answer leaves out.
    #[error("a rule requires the {0}")]
    Required(&'static str),
    /// A rule keeps the only one of its kind from being declared.
    #[error("the {0} can't be declared alone")]
    NotAlone(&'static str),
    /// A rule keeps a creature from being declared without enough others of a kind beside it.
    #[error("the {0} can't be declared without enough others beside it")]
    TooFewBeside(&'static str),
    /// A rule lets a creature be declared only alone.
    #[error("the {0} can be declared only alone")]
    OnlyAlone(&'static str),
    /// The wrong number of items was chosen.
    #[error("expected {expected} items but got {got}")]
    WrongCount {
        /// Required number.
        expected: usize,
        /// Supplied number.
        got: usize,
    },
    /// The attack costs more than its player can pay (CR 508.1h): an effect taxes the creatures that attack.
    #[error(
        "the attack costs {0}, which you cannot pay with the mana you can tap. Change the attackers and try again"
    )]
    AttackUnaffordable(String),
    /// The block costs more than its player can pay (CR 509.1d): an effect taxes the creatures that block.
    #[error(
        "the block costs {0}, which you cannot pay with the mana you can tap. Change the blockers and try again"
    )]
    BlockUnaffordable(String),
    /// The creatures tapped for a cost have less total power than it asks (crew).
    #[error("the creatures tapped have total power {got} but the cost asks {needed}")]
    TooLittlePower {
        /// The total power the cost asks.
        needed: u32,
        /// The total power of the creatures chosen.
        got: u32,
    },
    /// The cards exiled for a cost have less total mana value than it asks (collect evidence).
    #[error("the cards exiled have total mana value {got} but the cost asks {needed}")]
    TooLittleValue {
        /// The total mana value the cost asks.
        needed: u32,
        /// The total mana value of the cards chosen.
        got: u32,
    },
    /// The cards exiled for a cost have fewer card types among them than it asks (Nethergoyf's escape).
    #[error("the cards exiled have {got} card types among them but the cost asks {needed}")]
    TooFewCardTypes {
        /// The card types the cost asks.
        needed: u32,
        /// The card types among the cards chosen.
        got: u32,
    },
    /// The card or ability the answer plays cannot be played now, for the reason it carries.
    #[error("that cannot be played now ({:?})", .0.reason)]
    Refused(Box<crate::decision::Refusal>),
    /// The objects chosen for a cost are not what it takes.
    #[error("the cost takes {0}")]
    WrongPick(&'static str),
    /// What was chosen leaves a later target of the same spell or ability without a legal choice.
    #[error("{0} leave no legal choice for the rest. Choose others")]
    NoneLeft(&'static str),
    /// An attacker that needs several blockers (menace) was blocked by fewer.
    #[error("the attacker needs {needed} blockers together but got {got}")]
    TooFewBlockers {
        /// The fewest creatures that may block it.
        needed: usize,
        /// Creatures the answer blocks it with.
        got: usize,
    },
    /// A declaration names more creatures than a rule lets attack or block together ("no more than one creature can
    /// attack each combat").
    #[error("no more than {allowed} creatures may be declared together but {got} were")]
    TooManyCreatures {
        /// The most creatures the declaration may name.
        allowed: usize,
        /// Creatures the declaration names.
        got: usize,
    },
    /// An attacker that can't be blocked by more than some creatures was blocked by more.
    #[error("the attacker may be blocked by {allowed} creatures together at most but got {got}")]
    TooManyBlockers {
        /// The most creatures that may block it.
        allowed: usize,
        /// Creatures the answer blocks it with.
        got: usize,
    },
    /// Combat damage was not fully divided among the blockers.
    #[error("{power} damage must be divided among the blockers but {assigned} was assigned")]
    DamageSplit {
        /// Damage the attacker must assign.
        power: u32,
        /// Damage the answer assigned.
        assigned: u32,
    },
    /// Damage was left for the player or planeswalker attacked before every blocker had lethal damage.
    #[error("damage may go past the blockers only after each has lethal damage")]
    ExcessBeforeLethal,
    /// The mana payment is invalid.
    #[error("invalid payment: {0}")]
    Payment(#[from] PaymentError),
    /// An amount was divided so that the shares do not add up to it.
    #[error("{expected} must be divided but the shares add up to {got}")]
    WrongTotal {
        /// The amount to divide.
        expected: u32,
        /// What the shares add up to.
        got: u32,
    },
    /// A manual action the state does not allow.
    #[error("manual action refused: {0}")]
    Manual(#[from] crate::manual::ManualRefusal),
    /// A mana ability that cannot be undone now.
    #[error("the mana cannot be undone: {0}")]
    ManaUndo(#[from] crate::mana_undo::ManaUndoRefusal),
}
