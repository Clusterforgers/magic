//! Messages exchanged over the game socket.
//!
//! Both enums are internally tagged with `type`, so each message is one flat JSON object.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::teams::Teams;
use mtg_engine::decision::Refusal;
use mtg_engine::forecast::CombatForecast;
use mtg_engine::go_back::{GoBackOffer, GoBackRefusal};
use mtg_engine::manual::ManualAction;
use mtg_engine::stack_forecast::ForecastChange;
use mtg_engine::state::GameResult;
use mtg_engine::take_back::{TakeBackOffer, TakeBackRefusal};
use mtg_engine::tm1d_consult::OpeningAdvice;
use mtg_engine::turn::Step;
use mtg_engine::{Announcement, Answer, Decision, DecisionKind, Engine};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::chat::{ChatGif, ChatLine, ChatPerson, ChatReaction, ChatRefusal, ChatWho};
use crate::events::{EventBatch, EventView, LogHost, LogName};
use crate::view::StateView;

/// Version of this wire protocol; both sides state it in the handshake.
pub const PROTOCOL_VERSION: u32 = 3;

/// Identifies one pending decision so a stale answer cannot be applied to a later one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(transparent)]
pub struct DecisionId(pub u64);

/// Where a spectator watches from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum WatchSide {
    /// The table's side, which shows what everybody sees.
    Table,
    /// Beside this player: what they see, unless they hide it.
    Player(PlayerId),
}

impl WatchSide {
    /// The player beside whom it is; none for the table's side.
    pub fn player(self) -> Option<PlayerId> {
        match self {
            WatchSide::Table => None,
            WatchSide::Player(player) => Some(player),
        }
    }
}

/// A spectator as the table is told of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WatcherView {
    /// The name of the account.
    pub name: String,
    /// The player beside whom they sit; left out on the table's side. Whether that player hides their hand is not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub side: Option<PlayerId>,
    /// Whether they see the table's side only, since their account holds or held a seat of the game; left out otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub table_only: bool,
    /// Its account's number in the chat ([`crate::chat::ChatWho::Watcher`]), the same for all its pages; left out for one
    /// without an account, who has no voice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub number: Option<u32>,
    /// Whether the account sees or has seen the game from a player's side; left out otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub sees_hands: bool,
}

/// What went wrong, in terms a client can act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum ErrorCode {
    /// The client's protocol version is not supported.
    UnsupportedVersion,
    /// The message was malformed or arrived out of order.
    BadMessage,
    /// The game does not exist or the seat cannot be taken.
    UnknownGame,
    /// The answer refers to a decision that is no longer pending.
    StaleDecision,
    /// The engine rejected the answer as illegal.
    IllegalAnswer,
    /// The server failed; the game itself is unchanged.
    Internal,
    /// The table could not finish the move in time, or is busy with an earlier one; the move was not used and the game
    /// itself is unchanged.
    Unfinished,
}

/// How far the table is with a move that takes long, as [`ServerMessage::Working`] tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum WorkStage {
    /// The table works on the move; nothing else happens until it is done.
    Started,
    /// The move is done and the game goes on.
    Done,
    /// The table could not finish the move: it was taken back and the game stands where it stood before it.
    GaveUp,
}

/// One seat of the lobby, as [`ServerMessage::Lobby`] lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LobbySeat {
    /// The seat.
    pub seat: PlayerId,
    /// The name at the seat; empty for an open seat that nobody holds yet.
    pub name: String,
    /// Whether a client is connected to the seat right now.
    pub connected: bool,
    /// Whether the seat has pressed Ready and not taken it back. It stays set when the client goes away.
    pub ready: bool,
    /// The deck the seat plays, as the table may know it. Left out while the seat has none, which
    /// includes an open seat: the seat cannot press Ready until its holder chooses one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub deck: Option<SeatDeck>,
}

/// What the whole table is told of a seat's deck: its name and format and how many of its cards the
/// game cannot run on its own, never the name of a card (`docs/deck-check.md`, Decisions).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SeatDeck {
    /// The deck's name, as its owner wrote it or as a built-in deck is called.
    pub name: String,
    /// The deck's format key, such as `modern` or `commander`; `normal` for a built-in deck.
    pub format: String,
    /// Copies of the main deck's cards that are not verified, which the table resolves by hand in
    /// part or in whole. Zero for a deck the game plays entirely.
    pub manual_cards: u32,
    /// How many rules of the table's format the deck breaks (`docs/deck-check.md`): a warning for everyone at the
    /// table, never a refusal. Zero for a deck that is legal here; the rules broken are told only to its owner.
    #[serde(default)]
    pub warnings: u32,
}

/// Whether the table plays with manual cards: some seat's deck holds cards the game does not run whole, which their
/// controllers do by hand with manual actions (`docs/engine.md`, Manual actions). A seat without a deck says nothing.
pub fn manual_play(seats: &[LobbySeat]) -> bool {
    seats
        .iter()
        .filter_map(|seat| seat.deck.as_ref())
        .any(|deck| deck.manual_cards > 0)
}

/// How long a seat asks the server to pass priority for it (see [`ClientMessage::Yield`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum YieldUntil {
    /// Until the stack is empty.
    Resolve,
    /// Until the turn ends.
    EndOfTurn,
    /// Until the seat's own next turn begins.
    MyTurn,
    /// Until the seat's own next turn begins, through every object and stop: only a decision with a real choice is asked.
    MyTurnThrough,
}

/// Whose turns a stop applies to (see [`ClientMessage::SetStop`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub enum StopSide {
    /// The turns of the seat that holds the stop.
    Own,
    /// The turn of any opponent.
    Opponent,
}

/// A step at which a seat asks to be given priority (see [`ClientMessage::SetStop`]).
///
/// Ordered own side first, then by turn order, which is the order the server lists them in. A seat holds one
/// stop per side and step, so `keep`, the last field, never decides where a stop is listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct Stop {
    /// Whose turns the stop is for.
    pub side: StopSide,
    /// The step; only a step where a player gets priority can hold a stop, so never untap or cleanup.
    pub step: Step,
    /// How long the stop lasts: false until that step has passed once, true until it is cleared.
    pub keep: bool,
}

/// How much of the game a seat plays by hand (see [`ClientMessage::FullControl`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum FullControlMode {
    /// The server passes for the seat by its usual rules.
    #[default]
    Off,
    /// The seat is asked at every step until it has passed once, then the mode returns to `Off`.
    NextWindow,
    /// The seat is asked at every step until it turns the mode off.
    Held,
}

/// The decisions a seat lets the server answer for it with the plain answer, and its smart stops (see
/// [`ClientMessage::AutoChoices`]).
///
/// Full Control overrides them: a seat in Full Control is asked every question at every step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[allow(clippy::struct_excessive_bools)] // independent settings, each its own switch
pub struct AutoChoices {
    /// Its triggers go on the stack in the order they triggered, by timestamp.
    pub order_triggers: bool,
    /// Combat damage goes lethal to each blocker in order, the rest to the last one or past them with trample.
    pub assign_damage: bool,
    /// A step where a permanent of the seat has an ability its timing lets it use becomes a window for it.
    #[serde(default)]
    pub smart_stops: bool,
    /// Every triggered ability on top of the stack, any seat's, is passed for at once at the seat's priority, out of
    /// Full Control; left out (false) when off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub skip_triggers: bool,
    /// "Always pay for me": a mana payment plain mana makes (the pool and mana abilities that add mana and do nothing
    /// else; no life, help, sacrifice or paid ability) is paid at once, out of Full Control; left out (false) when off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub auto_pay: bool,
    /// With `auto_pay`, every payment the game's automatic payment makes is paid at once too (life, a sacrifice,
    /// convoke, a paid ability), except one that would take the seat's last life; left out (false) when off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub auto_pay_all: bool,
    /// "Always show the payment": a payment of the seat's own spell or ability that can be made in one way only is asked
    /// like every other; left out (false) it is made at once, out of Full Control.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub show_payment: bool,
    /// "Pay for me when nothing I hold needs the mana": a payment of plain mana that leaves the seat able to pay for all it
    /// holds that any other payment would is made for it, out of Full Control. It reads the seat's hand, so the payment is
    /// made after the wait that hides an empty hand, never at once; left out (false) when off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub pay_settled: bool,
    /// "Skip stops with nothing new to do": a lasting stop asks only a seat that can act, and the seat's own second main
    /// phase is passed for while nothing happened since its first and nobody had an attack to choose. A one-turn stop
    /// asks as ever; left out (false) when off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub skip_idle: bool,
    /// Which objects on top of the stack the seat is asked at; left out when it is asked at all of them.
    #[serde(default, skip_serializing_if = "StackStops::is_all")]
    #[ts(as = "Option<StackStops>", optional)]
    pub stack_stops: StackStops,
}

/// Which spells and abilities on top of the stack a seat is asked at (see [`AutoChoices::stack_stops`]).
///
/// The server passes for the seat at every other object, out of Full Control. `Opponents` and `Aimed` read what every
/// player sees (who controls the object and what it targets), never the seat's hand or what it could do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum StackStops {
    /// Every object, by the usual windows.
    #[default]
    All,
    /// Every object, but its own only while something it could do may be a response to a spell or ability on the stack.
    ///
    /// This level alone reads what the seat could do, so the server passes for the seat after the wait that hides an
    /// empty hand, never at once.
    Answerable,
    /// Only an opponent's object: the seat's own and its teammates' resolve unasked.
    Opponents,
    /// Only an opponent's object that targets the seat, a teammate or something one of them controls or owns.
    Aimed,
}

impl StackStops {
    /// Whether the seat is asked at every object, which is what an absent field reads as.
    #[must_use]
    pub fn is_all(&self) -> bool {
        *self == StackStops::All
    }

    /// The word the level is written as on the wire and in an account's preferences.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            StackStops::All => "All",
            StackStops::Answerable => "Answerable",
            StackStops::Opponents => "Opponents",
            StackStops::Aimed => "Aimed",
        }
    }
}

/// A triggered or activated ability a seat lets resolve unasked for the rest of the game (see
/// [`ClientMessage::AutoYield`]).
///
/// Keyed by what every player reads on the stack: the source's name and the ability's words, so a seat can yield to
/// an ability of any seat and the key never names a hidden card. Two unworded abilities of one source share a key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct AutoYield {
    /// The name of the ability's source, as the stack shows it to every player.
    pub name: String,
    /// The ability's rules text as the stack shows it; empty for an ability the card writer cannot word.
    pub text: String,
}

/// The most rules a seat holds by [`ClientMessage::AutoSkip`].
pub const MAX_AUTO_SKIPS: usize = 64;

/// The most triggers an [`AutoSkip::Order`] rule puts in order.
pub const MAX_ORDER_TRIGGERS: usize = 16;

/// One of a seat's own triggered abilities as a trigger-order rule keys it (see [`AutoSkip::Order`]): the name of its
/// source as every player reads it and the ability's index among the rules of the source's card.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct TriggerKey {
    /// The name of the trigger's source, as every player sees it.
    pub name: String,
    /// The ability's index among the rules of the source's card (`TriggerEntry.ability`).
    pub ability: u32,
}

/// A question about its own triggers a seat lets the server answer for the rest of the game (see
/// [`ClientMessage::AutoSkip`]).
///
/// Like the yields, a rule reads only what every player sees and never applies in Full Control.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "kind")]
pub enum AutoSkip {
    /// Answers every yes-or-no question ("you may …") that the seat's own ability with this key, an optional trigger most
    /// often, asks it about its source while it resolves; one rule per key.
    Answer {
        /// The ability, keyed as on the stack.
        ability: AutoYield,
        /// The answer given.
        yes: bool,
    },
    /// Puts the seat's triggers on the stack in this order (the last on top) whenever exactly these go on together; one
    /// rule per set of triggers.
    Order {
        /// The triggers, in the order they go on the stack.
        triggers: Vec<TriggerKey>,
    },
}

impl AutoSkip {
    /// What tells two rules apart: a new rule replaces the one with the same key, and a cancel names it.
    #[must_use]
    pub fn key(&self) -> AutoSkip {
        match self {
            AutoSkip::Answer { ability, .. } => AutoSkip::Answer {
                ability: ability.clone(),
                yes: false,
            },
            AutoSkip::Order { triggers } => {
                let mut triggers = triggers.clone();
                triggers.sort();
                AutoSkip::Order { triggers }
            }
        }
    }
}

/// A message from a client to the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum ClientMessage {
    /// First message: identifies the game and the protocol version the client speaks.
    Join {
        /// The client's [`PROTOCOL_VERSION`].
        protocol_version: u32,
        /// The game to join.
        game: String,
        /// Display name for chat and the log.
        name: String,
        /// Whether the client is a phone, for the anonymous sums of how long choices take; left out by a client that
        /// does not say.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        phone: Option<bool>,
        /// The side a spectator watches from, so the first snapshot is already the right one; left out for the
        /// first player's who shows their hand. Means nothing for a seat.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        side: Option<WatchSide>,
    },
    /// A spectator watches from another side; answered with [`ServerMessage::Watching`] and a fresh snapshot. It is the
    /// one message a spectator may send besides `Resync`. A seat may send it once its whole team is out of the game: it
    /// then sees the game as a spectator does until it connects again.
    WatchFrom {
        /// The side to watch from.
        side: WatchSide,
    },
    /// Sets whether this seat keeps its hand from spectators in this game, in the lobby or while it runs;
    /// [`ServerMessage::HandHidden`] says what the server holds, to this seat alone.
    HideHand {
        /// Whether spectators see card backs.
        on: bool,
    },
    /// The player is ready for the game to start.
    Ready,
    /// The player takes [`ClientMessage::Ready`] back, until the game starts; harmless after that.
    NotReady,
    /// Answers the pending decision with this id.
    Answer {
        /// The decision being answered.
        decision: DecisionId,
        /// The chosen answer, built from the decision's options.
        answer: Answer,
    },
    /// [`ClientMessage::Answer`] that stands for every equal trigger waiting behind the one that asks
    /// (`AskingView::same`): each of them is given the same answer in its turn, while it still asks the same and the
    /// answer is still legal. A question that stands alone is answered as by `Answer`.
    AnswerSame {
        /// The decision being answered.
        decision: DecisionId,
        /// The chosen answer, built from the decision's options.
        answer: Answer,
    },
    /// Asks what combat damage would do if `answer` were given to the pending decision `decision`, or what the spell being
    /// cast would change with the targets of a `ChooseTargets` answer, without giving it.
    ///
    /// Advisory: the server replies with exactly one [`ServerMessage::Forecast`], never an error, and logs nothing.
    Preview {
        /// The decision the answer is for.
        decision: DecisionId,
        /// The answer to try, built from the decision's options like a real one.
        answer: Answer,
    },
    /// A chat line for the table, from a seat or a spectator; one that is not taken is answered with
    /// [`ServerMessage::ChatRefused`], an empty one with nothing.
    Chat {
        /// The text.
        text: String,
        /// Whom the writer picked from the list of names, to tell two people of one name apart; the server reads the
        /// `@name`s in the text itself.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<ChatWho>>", optional)]
        calls: Vec<ChatWho>,
    },
    /// A GIF for the table as a line of its own, from a seat or a spectator; one that is not the service's is refused with
    /// [`ServerMessage::ChatRefused`].
    ChatGif {
        /// The GIF.
        gif: ChatGif,
    },
    /// Puts an emoji on a line of the chat or takes one's own away, from a seat or a spectator. What is not one emoji, or
    /// a line the table has forgotten, is ignored; a refusal is [`ServerMessage::ChatRefused`].
    ChatReact {
        /// The line's number.
        line: u64,
        /// One emoji.
        emoji: String,
        /// Whether it is put there or taken away.
        on: bool,
    },
    /// Shows an emoji to the whole table for a moment, from a seat or a spectator; the replay shows it again where it was made.
    TableReact {
        /// One emoji.
        emoji: String,
        /// The spell or ability on the stack it is about; one that is not there any more is left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        about: Option<ObjectId>,
    },
    /// Advises teammate `to` on their keep or mulligan, or on the cards they bottom (CR 805.3a); under shared team turns
    /// only. The server tells the team with [`ServerMessage::Consulted`], or refuses with `Error{IllegalAnswer}`.
    Consult {
        /// The teammate advised.
        to: PlayerId,
        /// The advice.
        advice: OpeningAdvice,
    },
    /// Does something by hand at any time, whoever the pending decision belongs to (a seat in the game only).
    ///
    /// The server applies it between decisions, answers a refusal with `Error{IllegalAnswer}` and shows the change to
    /// the table as an event batch that starts with `ManualAction`; a pending decision the change alters is sent again
    /// with a new id and the clock it had. Never answers or passes the pending decision.
    Manual {
        /// What the seat does.
        action: ManualAction,
    },
    /// The player gives up.
    Concede,
    /// Asks for a fresh snapshot, for example after a reconnect or a gap in the event stream.
    Resync,
    /// Turns "pass for me when I cannot act" on or off for this seat.
    ///
    /// While it is on, a priority decision whose `can_act` is false is answered with a pass by the
    /// server and never sent. Kept per seat for the life of the game (a resumed game starts every seat
    /// at the server default); the next messages the seat receives show its effect.
    AutoPass {
        /// The new setting.
        enabled: bool,
    },
    /// Asks the server to pass priority for this seat until `until`; [`ServerMessage::Yielding`] says when it starts or ends.
    ///
    /// While it lasts the server answers each `Priority` decision of the seat with a pass and never sends it; the
    /// pending one is passed at once. It ends, and decisions come as usual, when an opponent puts a new object on
    /// the stack, at `until`, when the seat leaves the game and on `CancelYield`; what the seat could do about it
    /// never matters. Other decisions (attackers, blockers, a discard, a payment) are always sent and leave it as
    /// it is. A new `Yield` replaces the old one. Kept in memory per seat: a resumed game starts with none.
    Yield {
        /// How long to pass for.
        until: YieldUntil,
    },
    /// Ends this seat's yield, if it has one.
    CancelYield,
    /// Asks the table to take back this seat's last cast, activation or land play.
    ///
    /// Refused with [`ServerMessage::TakeBackRefused`] when the engine cannot undo it, and with `Error{BadMessage}`
    /// while another take-back is being asked. Otherwise every other seat in the game is asked
    /// ([`ServerMessage::TakeBackAsked`]); bots agree at once.
    TakeBack,
    /// This seat's answer to the open take-back request.
    TakeBackVote {
        /// True to agree.
        approve: bool,
    },
    /// Takes back this seat's passes to the earlier step [`ServerMessage::GoBackOffer`] names.
    ///
    /// Refused with [`ServerMessage::GoBackRefused`] when something irreversible happened since, and with
    /// `Error{BadMessage}` while this seat's request is open. When other people passed since, each of them is asked
    /// first ([`ServerMessage::GoBackAsked`]); otherwise it happens at once.
    GoBack,
    /// Takes back the pass this seat gave before it held priority ([`ServerMessage::PassHeld`]): it is asked again.
    ///
    /// Nobody else hears of it and nobody is asked. Nothing happens when the pass has taken effect meanwhile.
    TakeBackPass,
    /// This seat's answer to the open go-back request it is asked about.
    GoBackVote {
        /// True to agree.
        approve: bool,
    },
    /// Withdraws this seat's open go-back request.
    CancelGoBack,
    /// Sets or clears one of this seat's stops: a step at which the seat asks to be given priority.
    ///
    /// Only a step where a player gets priority can hold a stop. `Untap` and `Cleanup` are refused, set or
    /// cleared alike, with `Error{BadMessage}`: nothing changes and no resync is needed. `keep` says how long
    /// a stop that is set lasts: false until that step has passed once, true until it is cleared; setting a
    /// stop that is already set replaces its `keep` (a lasting stop becomes a one-turn one and back), and
    /// clearing ignores it. A request that changes the seat's stops, `keep` included, is answered with
    /// [`ServerMessage::Stops`], one that changes nothing with silence. A seat that is out of the game, or a
    /// game that is over, gets `Error{BadMessage}` too. The server holds the stops per seat in memory, from the
    /// lobby on, and only stores and reports them for now: no seat is asked at a stop yet.
    SetStop {
        /// Whose turns the stop is for.
        side: StopSide,
        /// The step; refused unless a player gets priority in it.
        step: Step,
        /// True to set the stop, false to clear it.
        on: bool,
        /// With `on`: false drops the stop once that step has passed, true keeps it until it is cleared.
        keep: bool,
    },
    /// Sets how much of the game this seat plays by hand; [`ServerMessage::FullControl`] says what the server holds.
    ///
    /// Kept per seat in memory like the stops, and only stored and reported for now: no seat is asked at every
    /// step yet. Answered like [`ClientMessage::SetStop`]: [`ServerMessage::FullControl`] when the mode changes,
    /// silence when it does not, `Error{BadMessage}` from a seat that is out of the game.
    FullControl {
        /// The new mode.
        mode: FullControlMode,
    },
    /// Sets whether this seat ends its own turns by hand; [`ServerMessage::EndTurnByHand`] says what the server holds.
    ///
    /// While it is on, the seat is asked at each priority decision of its own end step, whether it can act or not,
    /// so passing for it never carries its turn into the next seat's; a yield the seat asks for still passes through.
    /// Kept per seat in memory like the stops and answered like [`ClientMessage::FullControl`].
    EndTurnByHand {
        /// True to end the seat's turns by hand.
        on: bool,
    },
    /// Sets which decisions the server answers for this seat; [`ServerMessage::AutoChoices`] says what it holds.
    ///
    /// Applies from the next decision on, never while the seat is in Full Control. Kept per seat in memory like the
    /// stops and answered like [`ClientMessage::FullControl`].
    AutoChoices {
        /// The new settings.
        choices: AutoChoices,
    },
    /// Lets the ability `object` is on the stack, and every later one with its [`AutoYield`] key, resolve unasked.
    ///
    /// The server passes for the seat whenever such an ability is on top of the stack, out of Full Control, for the
    /// rest of the game; [`ServerMessage::AutoYields`] says what it holds. A spell, an object off the stack or an
    /// ability whose source is hidden from some player is refused with `Error{BadMessage}`. Kept per seat in memory
    /// like the stops.
    AutoYield {
        /// The ability on the stack.
        object: ObjectId,
    },
    /// Takes back a yield of [`ClientMessage::AutoYield`]; one the seat does not hold changes nothing.
    ClearAutoYield {
        /// The key of the yield.
        ability: AutoYield,
    },
    /// Adds these yields to the seat's own, as if it had chosen each by [`ClientMessage::AutoYield`]: the client sends the
    /// ones its account keeps at `Welcome`. More than [`crate::rest::MAX_AUTO_YIELDS`] are refused with `Error{BadMessage}`.
    LoadAutoYields {
        /// The keys to add.
        yields: Vec<AutoYield>,
    },
    /// Lets the server answer a question about the seat's own triggers by `rule` for the rest of the game, from the
    /// next such question on; [`ServerMessage::AutoSkips`] says what it holds.
    ///
    /// A rule replaces the seat's rule with the same key ([`AutoSkip::key`]). A key with no name, an order of fewer
    /// than two or more than [`MAX_ORDER_TRIGGERS`] triggers, and a rule past
    /// [`MAX_AUTO_SKIPS`] are refused with `Error{BadMessage}`. Kept per seat in memory like the stops.
    AutoSkip {
        /// The rule.
        rule: AutoSkip,
    },
    /// Takes back the seat's rule with the key of `rule`; one it does not hold changes nothing.
    CancelAutoSkip {
        /// The rule, matched by its key.
        rule: AutoSkip,
    },
}

/// A message from the server to one client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum ServerMessage {
    /// Reply to [`ClientMessage::Join`].
    Welcome {
        /// The server's [`PROTOCOL_VERSION`].
        protocol_version: u32,
        /// The game joined.
        game: String,
        /// The seat this client plays.
        player: PlayerId,
        /// Number of seats at the table.
        seats: u32,
        /// Whether the server passes for this seat when it cannot act (see [`ClientMessage::AutoPass`]).
        auto_pass: bool,
        /// The yield the server holds for this seat, if any (see [`ClientMessage::Yield`]).
        yielding: Option<YieldUntil>,
        /// The stops the server holds for this seat, in the order of [`ServerMessage::Stops`].
        stops: Vec<Stop>,
        /// The Full Control mode the server holds for this seat (see [`ClientMessage::FullControl`]).
        full_control: FullControlMode,
        /// Whether the server holds this seat at its own end step (see [`ClientMessage::EndTurnByHand`]).
        #[serde(default)]
        end_turn_by_hand: bool,
        /// The decisions the server answers for this seat (see [`ClientMessage::AutoChoices`]).
        #[serde(default)]
        auto_choices: AutoChoices,
        /// The abilities this seat lets resolve unasked, in key order (see [`ClientMessage::AutoYield`]).
        #[serde(default)]
        auto_yields: Vec<AutoYield>,
        /// The rules by which the server answers this seat's questions about its own triggers, in key order (see
        /// [`ClientMessage::AutoSkip`]).
        #[serde(default)]
        auto_skips: Vec<AutoSkip>,
    },
    /// Who is at the table before the game starts.
    ///
    /// Sent to every connected seat right after its `Welcome` and again whenever a seat joins, leaves or
    /// disconnects, presses [`ClientMessage::Ready`] or takes it back. Never sent once the game runs: the
    /// opening events take over, and a client that joins a running game gets a snapshot instead.
    Lobby {
        /// Every seat in seat order.
        seats: Vec<LobbySeat>,
        /// How many seats still have to press Ready before the game starts.
        needed: u32,
        /// The teams of the table and the team of each seat; left out when every player plays alone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        teams: Option<Teams>,
    },
    /// The client must answer; the engine's legal options are inside.
    Decision {
        /// Echo this id in the answer.
        id: DecisionId,
        /// The question with every legal option.
        decision: Decision,
        /// Milliseconds the seat has left when this is sent; absent for a decision without a clock.
        /// At the end the server answers for the seat (a pass, or no blocks) and this decision goes stale.
        /// A decision sent again after a reconnect carries the time that is left, not the time it started with.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        deadline_ms: Option<u64>,
        /// Milliseconds after this message arrives at which the countdown shows; absent when there is no clock or the
        /// countdown shows at once. The clock runs from the moment the decision is issued all the same.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        show_after_ms: Option<u64>,
        /// The spell or ability that asks, as this seat may see it; absent for a decision none asks (priority, combat,
        /// the opening hand).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        asking: Option<Box<crate::asking::AskingView>>,
    },
    /// The reply to [`ClientMessage::Preview`]: what combat damage would do for the attack or block tried, or what the
    /// spell being cast would change with the targets tried.
    Forecast {
        /// The decision the preview named, echoed.
        decision: DecisionId,
        /// The engine's combat forecast, or null when there is none to give: the decision is not pending for this seat,
        /// the answer is not a legal attack or block, or this seat is previewing faster than the server allows.
        forecast: Option<CombatForecast>,
        /// For a `ChooseTargets` answer of a spell, its stack forecast with those targets (the lines of
        /// `ObjectView.forecast`); left out when there is none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<ForecastChange>>", optional)]
        changes: Vec<ForecastChange>,
    },
    /// New events, projected for this client.
    Events(EventBatch),
    /// The whole game as this client may see it.
    Snapshot {
        /// Number of log events the snapshot already includes; the next batch starts here.
        seq: u64,
        /// The view.
        state: Box<StateView>,
        /// The latest events of the game as this client sees them, at most [`SNAPSHOT_LOG`](crate::SNAPSHOT_LOG): the
        /// event at index `i` has log position `seq - log.len() + i`. Left out while there are none (a game that has just
        /// started) or when the server leaves it out.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<EventView>>", optional)]
        log: Vec<EventView>,
        /// The names of objects the events of `log` can mention that `state` no longer shows (a token that died, a card put
        /// away), at most [`SNAPSHOT_NAMES`](crate::SNAPSHOT_NAMES), as this client saw them; a client names such a line
        /// from here. Left out while there are none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<LogName>>", optional)]
        names: Vec<LogName>,
        /// The host each attach event of `log` replaced, for those the client may read it for, by index into `log`; a
        /// client words such a line "moves from A to B" from here. Left out while there are none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<LogHost>>", optional)]
        hosts: Vec<LogHost>,
        /// Whether the log was cut back since the client's last batch (a take-back, or a cast backed out of with the
        /// mana tapped for it): the client drops what it holds from the first position of `log` on instead of
        /// merging. Left out while false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>", optional)]
        rewound: bool,
    },
    /// A line of the table's chat, sent to every seat and spectator.
    Chat(ChatLine),
    /// The chat as it stands, sent to a client that joins: always to a spectator, to a seat when somebody said
    /// something. It replaces what the client holds.
    ChatRoom {
        /// The latest lines (at most [`crate::chat::KEPT_CHAT_LINES`]), oldest first.
        lines: Vec<ChatLine>,
        /// The number of the watcher this is sent to ([`crate::chat::ChatWho::Watcher`]); absent for a seat.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        you: Option<u32>,
        /// The key the page asks KLIPY for GIFs with; absent when the server has none, and then there are no GIFs.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        gif_key: Option<String>,
    },
    /// The reactions to a line of the chat changed.
    ChatReacted {
        /// The line's number.
        line: u64,
        /// All its reactions now.
        reactions: Vec<ChatReaction>,
    },
    /// Somebody shows the table an emoji ([`ClientMessage::TableReact`]).
    TableReacted {
        /// The emoji.
        emoji: String,
        /// Who.
        by: ChatPerson,
        /// The object on the stack it is about.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        about: Option<ObjectId>,
    },
    /// What this client said last was not taken.
    ChatRefused {
        /// Why.
        reason: ChatRefusal,
    },
    /// A player's advice on a teammate's opening decision, sent to their team only (CR 805.3a).
    Consulted {
        /// The adviser.
        from: PlayerId,
        /// The teammate advised.
        to: PlayerId,
        /// The advice.
        advice: OpeningAdvice,
    },
    /// The last client message was rejected.
    Error {
        /// Machine-readable reason.
        code: ErrorCode,
        /// Human-readable detail.
        message: String,
        /// For an `IllegalAnswer` that plays a card or ability the engine cannot play now: which, and why, for the
        /// client's own words. Only the refused seat gets it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        refusal: Option<Refusal>,
    },
    /// The game is over.
    GameOver {
        /// How it ended.
        result: GameResult,
    },
    /// An admin ended the game: it has no result and nothing more is played. Sent to every seat and spectator just
    /// before the server closes their sockets with 4003.
    EndedByAdmin {
        /// What the admin wrote, if anything.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        reason: Option<String>,
    },
    /// A priority decision this seat was asked before it held priority counts no more: another seat did something first, or
    /// the table passes for this seat. Sent to that seat only; what it is asked next follows.
    Withdrawn {
        /// The decision.
        decision: DecisionId,
        /// Whether the seat had answered it with a play, which was not made.
        played: bool,
    },
    /// Whether the table holds a pass this seat gave before it had priority, which takes effect in its turn; until then
    /// [`ClientMessage::TakeBackPass`] takes it back. Sent to that seat only, when it changes.
    PassHeld {
        /// True while the pass waits, false once it was made, dropped or taken back.
        held: bool,
    },
    /// What this seat may ask the table to take back now (see [`ClientMessage::TakeBack`]); `None` when nothing.
    ///
    /// Sent when it changes, after the events of the step that changed it.
    TakeBackOffer {
        /// The last action of the seat that a take-back would undo.
        offer: Option<TakeBackOffer>,
    },
    /// A take-back request is open, or its waiting list changed; sent to every seat.
    TakeBackAsked {
        /// What would be undone and who asks.
        offer: TakeBackOffer,
        /// The seats whose answer is still awaited.
        waiting: Vec<PlayerId>,
        /// Milliseconds left before the request counts as declined.
        deadline_ms: u64,
    },
    /// The open take-back request ended; sent to every seat.
    TakeBackEnded {
        /// What was asked.
        offer: TakeBackOffer,
        /// How it ended.
        outcome: TakeBackOutcome,
    },
    /// This seat's take-back request was refused before anyone was asked.
    TakeBackRefused {
        /// Why.
        reason: TakeBackRefusal,
    },
    /// The earlier step this seat may go back to now (see [`ClientMessage::GoBack`]); `None` when none.
    ///
    /// Sent when it changes, after the events of the step that changed it.
    GoBackOffer {
        /// The step and the seat's pass there.
        offer: Option<GoBackOffer>,
    },
    /// This seat's `GoBack` was refused; nothing changed.
    GoBackRefused {
        /// Why.
        reason: GoBackRefusal,
    },
    /// A go-back request is open, or its waiting list changed; sent to every seat.
    GoBackAsked {
        /// The step and who asks.
        offer: GoBackOffer,
        /// The seats whose answer is still awaited.
        waiting: Vec<PlayerId>,
        /// Milliseconds left before the request counts as declined.
        deadline_ms: u64,
    },
    /// The open go-back request ended; sent to every seat.
    GoBackEnded {
        /// What was asked.
        offer: GoBackOffer,
        /// How it ended.
        outcome: TakeBackOutcome,
    },
    /// This seat's yield changed (see [`ClientMessage::Yield`]).
    ///
    /// Sent whenever it starts, is replaced or ends, after the events of the step that changed it and before
    /// the decision that follows. Ending covers every cause, so a client never works out when a yield stopped.
    Yielding {
        /// The yield now in force, or `None` when the seat is not yielding.
        until: Option<YieldUntil>,
    },
    /// The stops this seat holds changed (see [`ClientMessage::SetStop`]).
    ///
    /// Sent whenever the set the seat can see changes, whatever the cause, after the events of the step that
    /// changed it and before the decision that follows, like [`ServerMessage::Yielding`]. It lists every stop
    /// the seat holds with its `keep`, once each, own side first and each side in turn order, so the list
    /// replaces the client's. Replacing only the `keep` of a stop changes the list, so it is told too.
    Stops {
        /// The stops now held; empty when there are none.
        stops: Vec<Stop>,
    },
    /// This seat's Full Control mode changed (see [`ClientMessage::FullControl`]).
    ///
    /// Sent whenever the mode changes, whatever the cause, in the same place as [`ServerMessage::Stops`].
    FullControl {
        /// The mode now in force.
        mode: FullControlMode,
    },
    /// This seat's end-turn-by-hand setting changed (see [`ClientMessage::EndTurnByHand`]).
    ///
    /// Sent whenever it changes, whatever the cause, in the same place as [`ServerMessage::Stops`].
    EndTurnByHand {
        /// The setting now in force.
        on: bool,
    },
    /// The decisions the server answers for this seat changed (see [`ClientMessage::AutoChoices`]).
    ///
    /// Sent whenever they change, in the same place as [`ServerMessage::Stops`].
    AutoChoices {
        /// The settings now in force.
        choices: AutoChoices,
    },
    /// The abilities this seat lets resolve unasked changed (see [`ClientMessage::AutoYield`]).
    ///
    /// Sent whenever they change, in the same place as [`ServerMessage::Stops`].
    AutoYields {
        /// The whole list now held, in key order.
        yields: Vec<AutoYield>,
    },
    /// The rules by which the server answers this seat's questions about its own triggers changed (see
    /// [`ClientMessage::AutoSkip`]).
    ///
    /// Sent whenever they change, in the same place as [`ServerMessage::Stops`].
    AutoSkips {
        /// The whole list now held, in key order.
        rules: Vec<AutoSkip>,
    },
    /// A seat's bank of clock extensions changed with no event to carry it: an extension was spent at the deadline.
    ///
    /// Public: sent to every connected seat. An extension that is earned arrives in the `bank` of the seat's
    /// `PlayerView` in the batch of the events that ended the turn.
    Bank {
        /// The seat whose bank changed.
        seat: PlayerId,
        /// Extensions the seat now holds.
        bank: u8,
    },
    /// A seat's client connected or went away while the game runs, or a seat that is away was asked something.
    ///
    /// Public: sent to every other connected seat whenever the seat gains its first connection or loses its last one, and
    /// whenever a seat that is away is issued a decision or its clock is extended; a client that joins hears it for each
    /// seat that is away on a clock. A seat taken over by a new connection stays connected and nobody is told. Batches and
    /// snapshots carry the same flag in each `PlayerView`. Never stored, so a replay never sees it.
    Presence {
        /// The seat whose connection changed.
        seat: PlayerId,
        /// Whether a client is connected to it now.
        connected: bool,
        /// Milliseconds before the game answers for a seat that is away, counted from when this is sent; absent while it
        /// is connected or has no decision on a clock.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        deadline_ms: Option<u64>,
    },
    /// The table works on a move that takes long, is done with it, or gave it up (`docs/protocol.md`, Long moves).
    ///
    /// Public: sent to every connected client once a move has computed for about a second, and again when it ends. A
    /// move that is given up changes nothing: its seat hears `Error` with [`ErrorCode::Unfinished`], and every pending
    /// decision is sent again with its id and the time lost added to its clock. Never stored.
    Working {
        /// How far the table is.
        stage: WorkStage,
    },
    /// Who the game waits for now and what each of them decides; empty when it waits for nobody.
    ///
    /// Public: sent to every connected client whenever the list changes, and to a client that joins after its snapshot.
    /// Only the seat and the kind of each decision, never its options. A priority window the table passes for a seat
    /// that cannot act reads as that seat's priority, as the table view shows it. Never stored.
    Deciding {
        /// The seats asked now, in the order the server asks them, each with the kind of its decision.
        seats: Vec<DecidingView>,
    },
    /// Who watches the game now, and from which side.
    ///
    /// Sent to every connected seat and spectator whenever that changes, and to a seat that joins while some watch. The
    /// chat takes from it whom one can call. Never stored.
    Spectators {
        /// How many there are.
        count: u32,
        /// The spectators connected now, in the order they came.
        watchers: Vec<WatcherView>,
    },
    /// Where this spectator watches from; the snapshot that follows is seen from there. Sent before each snapshot of a
    /// spectator that is new, changed its side or is shown a hand hidden or shown.
    Watching {
        /// The player beside whom they sit; left out on the table's side.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        side: Option<PlayerId>,
        /// Whether they see the table's side only, since their account holds or held a seat of the game; left out
        /// otherwise.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>", optional)]
        table_only: bool,
    },
    /// Whether this seat keeps its hand from spectators ([`ClientMessage::HideHand`]). Told to this seat alone: after its
    /// `Welcome` and whenever it changes.
    HandHidden {
        /// Whether spectators see card backs.
        on: bool,
    },
    /// The decks drawn at random (`RANDOM_PRECON_DECK`, `RANDOM_OWN_DECK`), by their real names.
    ///
    /// Sent once to every connected client as the game starts, before its opening batch; the lobby showed only the
    /// kind of draw. Left unsent when no seat drew a deck. Never stored: the recipe holds the decks themselves.
    DecksRevealed {
        /// Each seat that drew its deck, in seat order.
        decks: Vec<RevealedDeck>,
    },
    /// The cards whose pictures this client may load before the table shows them ([`crate::deck_pictures`]): its own
    /// deck whole, every public list whole, and of the other seats only their commanders and companions, never a hidden
    /// list; with each seat's list as this client may look through it ([`crate::deck_lists`]).
    ///
    /// Sent after the snapshot of each sync (the start, a reconnect, a rewind); left unsent when there is none.
    DeckPictures {
        /// The cards, each once: the viewer's own first.
        cards: Vec<crate::pictures::PictureCard>,
        /// Each seat's list with the tokens it can make, in seat order; a seat with nothing to show is left out.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<crate::pictures::SeatList>>")]
        decks: Vec<crate::pictures::SeatList>,
    },
    /// The lines of the deck lists whose number of cards everybody has seen this game changed ([`crate::CardsSeen`]), the
    /// same for every seat and spectator.
    ///
    /// [`ServerMessage::DeckPictures`] starts it anew: the one after it names every line of which a copy has been seen.
    CardsSeen {
        /// The lines with their count now.
        cards: Vec<crate::seen::SeenCard>,
    },
}

/// A seat's deck drawn at random, as the start reveals it (see [`ServerMessage::DecksRevealed`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RevealedDeck {
    /// The seat.
    pub seat: PlayerId,
    /// The deck's name, as its owner wrote it or as the precon is called.
    pub name: String,
}

/// A seat the game waits for and the kind of decision it faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DecidingView {
    /// The seat asked.
    pub seat: PlayerId,
    /// What it decides.
    pub kind: DecisionName,
}

impl DecidingView {
    /// The public part of `decision`: its seat and kind.
    #[must_use]
    pub const fn of(decision: &Decision) -> DecidingView {
        DecidingView {
            seat: decision.player,
            kind: DecisionName::of(&decision.kind),
        }
    }

    /// What the table is told of `decision`, a decision `engine` waits on: its seat and kind, and for a question of an
    /// announcement the kind it began from, so neither a step nor a step back shows.
    #[must_use]
    pub fn told(engine: &Engine, decision: &Decision) -> DecidingView {
        let mut view = Self::of(decision);
        if engine.decision() == Some(decision)
            && let Some((announcement, _)) = engine.announcement()
        {
            view.kind = match announcement {
                Announcement::Play => DecisionName::Priority,
                Announcement::Attack => DecisionName::DeclareAttackers,
                Announcement::Block => DecisionName::DeclareBlockers,
            };
        }
        view
    }
}

/// The kind of a decision without its options, named as the variant of `DecisionKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum DecisionName {
    /// Keep or mulligan.
    Mulligan,
    /// Put cards on the bottom after a mulligan.
    BottomCards,
    /// Act or pass with priority.
    Priority,
    /// Pay a mana cost.
    PayMana,
    /// Declare attackers.
    DeclareAttackers,
    /// Declare blockers.
    DeclareBlockers,
    /// Assign combat damage.
    AssignDamage,
    /// Discard cards.
    Discard,
    /// Choose targets.
    ChooseTargets,
    /// Choose modes.
    ChooseMode,
    /// Choose a number.
    ChooseNumber,
    /// Name a card.
    ChooseName,
    /// Divide an amount.
    DivideAmount,
    /// Choose which counters a cost removes.
    RemoveCounters,
    /// Choose cards.
    ChooseCards,
    /// Put cards in order.
    OrderCards,
    /// Scry.
    Scry,
    /// Answer yes or no.
    YesNo,
    /// Choose an option.
    ChooseOption,
    /// Choose optional or alternative costs.
    ChooseCosts,
    /// Order triggered abilities.
    OrderTriggers,
    /// Choose which replacement effect applies first.
    ChooseReplacement,
    /// Repeat a loop a number of times or stop it.
    Loop,
    /// Choose dice of a roll: which to reroll, or which roll to ignore.
    R706ChooseDice,
    /// Divide creatures into piles instead of declaring blockers.
    R509BlockPiles,
    /// Assign creatures in no sector to sectors of space sculptor.
    P170aAssignSectors,
}

impl DecisionName {
    /// The name of `kind`.
    #[must_use]
    pub const fn of(kind: &DecisionKind) -> DecisionName {
        match kind {
            DecisionKind::Mulligan(_) => DecisionName::Mulligan,
            DecisionKind::BottomCards(_) => DecisionName::BottomCards,
            DecisionKind::Priority(_) => DecisionName::Priority,
            DecisionKind::PayMana(_) => DecisionName::PayMana,
            DecisionKind::DeclareAttackers(_) => DecisionName::DeclareAttackers,
            DecisionKind::DeclareBlockers(_) => DecisionName::DeclareBlockers,
            DecisionKind::AssignDamage(_) => DecisionName::AssignDamage,
            DecisionKind::Discard(_) => DecisionName::Discard,
            DecisionKind::ChooseTargets(_) => DecisionName::ChooseTargets,
            DecisionKind::ChooseMode(_) => DecisionName::ChooseMode,
            DecisionKind::ChooseNumber(_) => DecisionName::ChooseNumber,
            DecisionKind::ChooseName(_) => DecisionName::ChooseName,
            DecisionKind::DivideAmount(_) => DecisionName::DivideAmount,
            DecisionKind::RemoveCounters(_) => DecisionName::RemoveCounters,
            DecisionKind::ChooseCards(_) => DecisionName::ChooseCards,
            DecisionKind::OrderCards(_) => DecisionName::OrderCards,
            DecisionKind::Scry(_) => DecisionName::Scry,
            DecisionKind::YesNo(_) => DecisionName::YesNo,
            DecisionKind::ChooseOption(_) => DecisionName::ChooseOption,
            DecisionKind::ChooseCosts(_) => DecisionName::ChooseCosts,
            DecisionKind::OrderTriggers(_) => DecisionName::OrderTriggers,
            DecisionKind::ChooseReplacement(_) => DecisionName::ChooseReplacement,
            DecisionKind::Loop(_) => DecisionName::Loop,
            DecisionKind::R706ChooseDice(_) => DecisionName::R706ChooseDice,
            DecisionKind::R509BlockPiles(_) => DecisionName::R509BlockPiles,
            DecisionKind::P170aAssignSectors(_) => DecisionName::P170aAssignSectors,
        }
    }
}

/// How a request to the table ended: a take-back or a go-back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum TakeBackOutcome {
    /// Every seat agreed and the game was rebuilt without the action.
    Approved,
    /// A seat declined.
    Declined {
        /// The seat that declined.
        by: PlayerId,
    },
    /// A seat did not answer in time, which counts as declining.
    TimedOut {
        /// The first seat that had not answered.
        by: PlayerId,
    },
    /// The game moved on before every seat answered, so there was nothing left to take back.
    Withdrawn,
}
