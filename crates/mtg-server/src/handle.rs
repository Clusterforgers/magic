//! The cheap-clone front door to a running game actor.

use std::sync::Arc;
use std::time::Duration;

use mtg_core::house::HouseRuleError;
use mtg_core::ids::PlayerId;
use mtg_core::teams::Teams;
use mtg_db::Device;
use mtg_engine::Engine;
use mtg_engine::state::GameResult;
use mtg_protocol::{ClientMessage, SeatDeck, ServerMessage, WatchSide};
use thiserror::Error;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use crate::bots::BotSeat;
use crate::choice_times::ChoiceCounts;
use crate::game_id::GameId;
use crate::seat_deck::{ChosenDeck, SeatDecks};
use crate::seats::{Seats, WatchId, Watcher};
use crate::table::Reply;
use crate::talk::Talk;
use crate::user_id::UserId;
use crate::watching::Watch;

/// Why a seat could not be joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum JoinError {
    /// The game has no such seat, or nobody holds it yet (it is open).
    #[error("the game has no seat {0:?}")]
    NoSuchSeat(PlayerId),
    /// The game's task has ended.
    #[error("the game is closed")]
    Closed,
    /// A spectator came before the game started; there is no table to watch yet.
    #[error("the game has not started")]
    NotStarted,
    /// The table could not be shown in time; the client may try again.
    #[error("the table is busy")]
    Busy,
}

/// Why a lobby did not take a deck for a seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeckRefusal {
    /// The game has begun.
    Started,
    /// Nobody holds the seat, or the game was made without decks to choose.
    Gone,
    /// The seat pressed Ready; it takes that back first.
    Ready,
}

/// Why a lobby did not take new teams.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TeamsRefusal {
    /// The game has begun.
    Started,
    /// The teams do not fit the table.
    Invalid(HouseRuleError),
}

/// The game's task has ended, so nothing more can be sent to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the game is closed")]
pub struct GameClosed;

/// A snapshot of the actor's own bookkeeping, for tests, health checks and admin views.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameStatus {
    /// Whether the table plays with manual cards: the roster says so in the lobby, the start once the game runs.
    pub manual_play: bool,
    /// Whether the engine exists yet (the lobby is over).
    pub started: bool,
    /// Events in the game's log.
    pub events: u64,
    /// Fingerprint of the game state; `None` before the start.
    pub state_hash: Option<u64>,
    /// The seat that must answer next, if any.
    pub waiting_on: Option<PlayerId>,
    /// The result once the game is over.
    pub result: Option<GameResult>,
    /// Seats with a live connection, in seat order.
    pub connected: Vec<PlayerId>,
    /// Seats that pressed Ready and did not take it back, in seat order; every seat once the game runs.
    pub ready: Vec<PlayerId>,
    /// The commanders the seats lead, in seat order (`GameActor::listed_commanders`).
    pub commanders: Vec<mtg_protocol::rest::LobbyCommander>,
    /// Seats nobody holds (open for a join to claim, or given back), in seat order; none once the
    /// game runs.
    pub open: Vec<PlayerId>,
}

/// What a handle asked of the actor, and when.
#[derive(Debug)]
pub(crate) struct Sent {
    /// When the handle asked: a clock that had run out by then goes first.
    pub(crate) at: Instant,
    /// What it asked.
    pub(crate) command: Command,
}

/// The way from the handles of a game to its actor.
#[derive(Debug, Clone)]
pub(crate) struct Commands(mpsc::Sender<Sent>);

impl Commands {
    /// A queue of at most `length` commands (at least one) and where the actor reads it.
    pub(crate) fn new(length: usize) -> (Commands, mpsc::Receiver<Sent>) {
        let (sender, inbox) = mpsc::channel(length.max(1));
        (Commands(sender), inbox)
    }

    async fn send(&self, command: Command) -> Result<(), GameClosed> {
        let at = Instant::now();
        let sent = self.0.send(Sent { at, command }).await;
        sent.map_err(|_| GameClosed)
    }

    fn is_closed(&self) -> bool {
        self.0.is_closed()
    }
}

/// What a handle asks of the actor.
#[derive(Debug)]
pub(crate) enum Command {
    Join {
        seat: PlayerId,
        reply: Reply<Result<mpsc::Receiver<ServerMessage>, JoinError>>,
    },
    /// Connects one more spectator.
    Watch {
        who: Watcher,
        side: Option<WatchSide>,
        reply: Reply<Result<Watch, JoinError>>,
    },
    /// Some spectator's side or view of a hand changed; the seats hold it already.
    Turned,
    Message {
        seat: PlayerId,
        message: ClientMessage,
    },
    /// Something a spectator says.
    WatcherSays {
        /// The account of the spectator.
        account: UserId,
        /// What it says.
        talk: Talk,
    },
    Leave {
        seat: PlayerId,
    },
    /// A server bot plays the seat.
    Bot {
        seat: PlayerId,
    },
    /// Counts from now on how long the people at the table take over their choices.
    TimeChoices {
        /// Where the counts go.
        counts: ChoiceCounts,
    },
    /// Says on what class of device a seat's newest connection plays.
    Device {
        /// The seat.
        seat: PlayerId,
        /// The class of device.
        device: Device,
    },
    /// Names the person at a seat of the lobby, or empties the seat.
    Seat {
        seat: PlayerId,
        /// The name now at the seat; `None` once the seat is open again.
        name: Option<String>,
        /// The deck the person brings, instead of the one the game was made with.
        deck: Option<ChosenDeck>,
        /// The bot that plays the seat instead of a person.
        bot: Option<BotSeat>,
        /// Whether the lobby took the change (not once the game runs).
        reply: oneshot::Sender<bool>,
    },
    /// Sets the deck a seat of the lobby plays.
    Deck {
        seat: PlayerId,
        deck: ChosenDeck,
        /// What the table now knows of the deck, or why the lobby did not take it.
        reply: oneshot::Sender<Result<SeatDeck, DeckRefusal>>,
    },
    /// Sets the teams of the lobby.
    Teams {
        teams: Option<Teams>,
        /// Whether the lobby took the teams, or why not.
        reply: oneshot::Sender<Result<(), TeamsRefusal>>,
    },
    /// Stops the lobby from starting, or lets it start again.
    Closing {
        /// True to stop it, false to take that back.
        on: bool,
        /// Whether the lobby took the change (not once the game runs).
        reply: oneshot::Sender<bool>,
    },
    Status {
        reply: Reply<GameStatus>,
    },
    /// A copy of the running engine, for a server bot to search; `None` in the lobby.
    Table {
        /// The seat that searches.
        seat: PlayerId,
        reply: Reply<Option<Box<Engine>>>,
    },
    /// The decks of the seats; `None` for a game made without any to choose.
    Decks {
        reply: oneshot::Sender<Option<Arc<SeatDecks>>>,
    },
    /// Ends the game for an admin: every seat and spectator hears why, and the actor stops.
    Abort {
        /// What the admin wrote.
        reason: Option<String>,
        /// False, with nothing changed, when the game already had a result.
        reply: oneshot::Sender<bool>,
    },
}

/// A cheap-to-clone reference to one game; the game lives while any handle does.
#[derive(Debug, Clone)]
pub struct GameHandle {
    id: GameId,
    commands: Commands,
    /// The status the actor published last, between two of its commands.
    glance: watch::Receiver<Option<GameStatus>>,
    /// The connections of the game, for what must not wait until the actor is free: whose hand spectators see.
    seats: Seats,
}

impl GameHandle {
    pub(crate) fn new(
        id: GameId,
        commands: Commands,
        glance: watch::Receiver<Option<GameStatus>>,
        seats: Seats,
    ) -> GameHandle {
        GameHandle {
            id,
            commands,
            glance,
            seats,
        }
    }

    /// The game this handle talks to.
    pub fn id(&self) -> GameId {
        self.id
    }

    /// Connects `seat`, replacing any earlier connection, and returns its queue of server messages.
    ///
    /// The queue starts with `Welcome`, then (once the game runs) a snapshot and the seat's pending
    /// decision. It is bounded: a client that stops reading is dropped and must join again.
    pub async fn join(&self, seat: PlayerId) -> Result<mpsc::Receiver<ServerMessage>, JoinError> {
        let (reply, answer) = Reply::new();
        self.commands
            .send(Command::Join { seat, reply })
            .await
            .map_err(|_| JoinError::Closed)?;
        answer.await.map_err(|_| JoinError::Closed)?
    }

    /// Connects a nameless spectator on the table's side; see [`GameHandle::watch_as`].
    pub async fn watch(&self) -> Result<mpsc::Receiver<ServerMessage>, JoinError> {
        let (_, queue) = self
            .watch_as(Watcher::default(), Some(WatchSide::Table))
            .await?;
        Ok(queue)
    }

    /// Connects the spectator `who` once the game runs and returns its name in the game and its queue: `Welcome` naming the
    /// spectator viewer, where it sits, a snapshot of what it may see from there, then the batches of that side. Without a
    /// `side` it sits beside the first player who shows their hand. Bounded like a seat's queue.
    pub async fn watch_as(
        &self,
        who: Watcher,
        side: Option<WatchSide>,
    ) -> Result<Watch, JoinError> {
        let (reply, answer) = Reply::new();
        self.commands
            .send(Command::Watch { who, side, reply })
            .await
            .map_err(|_| JoinError::Closed)?;
        answer.await.map_err(|_| JoinError::Closed)?
    }

    /// Moves the spectator `id` to another side; the snapshot from there arrives on its queue.
    pub async fn watch_from(&self, id: WatchId, side: WatchSide) -> Result<(), GameClosed> {
        self.seats.turn_to(id, side.player());
        self.turned().await
    }

    /// Leaves whoever watches as the account `user` the table's side only, since it holds a seat of the game now.
    pub(crate) async fn table_only(&self, user: UserId) -> Result<(), GameClosed> {
        self.seats.table_only(user);
        self.turned().await
    }

    /// Sets whether `seat` keeps its hand from spectators, for the registry, which has stored it: the account's setting as
    /// it takes the seat, or what a restart found.
    pub(crate) async fn start_hidden(&self, seat: PlayerId, on: bool) -> Result<(), GameClosed> {
        self.seats.hide_hand(seat, on);
        self.commands
            .send(Command::Message {
                seat,
                message: ClientMessage::HideHand { on },
            })
            .await
            .map_err(|_| GameClosed)
    }

    /// Has the actor show the spectators what changed for them.
    async fn turned(&self) -> Result<(), GameClosed> {
        self.commands
            .send(Command::Turned)
            .await
            .map_err(|_| GameClosed)
    }

    /// Delivers a client message on behalf of `seat`; replies arrive on the seat's queue. A hand is hidden before the
    /// message is delivered, however long the game is busy: no card of it goes to a spectator from then on.
    pub async fn send(&self, seat: PlayerId, message: ClientMessage) -> Result<(), GameClosed> {
        if let ClientMessage::HideHand { on } = message {
            self.seats.hide_hand(seat, on);
        }
        self.commands
            .send(Command::Message { seat, message })
            .await
            .map_err(|_| GameClosed)
    }

    /// Delivers what the spectator `account` says; a reply arrives on its queue.
    pub async fn watcher_says(&self, account: UserId, talk: Talk) -> Result<(), GameClosed> {
        self.commands
            .send(Command::WatcherSays { account, talk })
            .await
            .map_err(|_| GameClosed)
    }

    /// Disconnects `seat`; the game waits for it to return.
    ///
    /// This closes whichever connection the seat has now, so a client that was already replaced
    /// by a newer join should simply drop its queue instead.
    pub async fn leave(&self, seat: PlayerId) {
        // A closed game has no connections left to drop, so there is nothing to report.
        let _ = self.commands.send(Command::Leave { seat }).await;
    }

    /// Notes that a server bot plays `seat`: its passes never stop another seat going back a step.
    pub async fn mark_bot(&self, seat: PlayerId) {
        // A closed game has no going back left to judge.
        let _ = self.commands.send(Command::Bot { seat }).await;
    }

    /// Counts into `counts` from now on how long the people at the table take over their choices.
    pub async fn time_choices(&self, counts: ChoiceCounts) {
        // A closed game has no choices left to time.
        let _ = self.commands.send(Command::TimeChoices { counts }).await;
    }

    /// Says on what class of device the newest connection of `seat` plays.
    pub async fn device(&self, seat: PlayerId, device: Device) {
        // A closed game has no choices left to time.
        let _ = self.commands.send(Command::Device { seat, device }).await;
    }

    /// Puts `name` at `seat` of the lobby and tells the table. False, and nothing changed, once
    /// the game runs.
    pub(crate) async fn occupy(&self, seat: PlayerId, name: String) -> Result<bool, GameClosed> {
        self.seat(seat, Some(name), None, None).await
    }

    /// Like [`GameHandle::occupy`], with the person bringing `deck` instead of the one the seat was
    /// made with.
    pub(crate) async fn occupy_with(
        &self,
        seat: PlayerId,
        name: String,
        deck: Option<ChosenDeck>,
    ) -> Result<bool, GameClosed> {
        self.seat(seat, Some(name), deck, None).await
    }

    /// Like [`GameHandle::occupy_with`], with `bot` playing the seat.
    pub(crate) async fn occupy_by_bot(
        &self,
        bot: BotSeat,
        name: String,
        deck: Option<ChosenDeck>,
    ) -> Result<bool, GameClosed> {
        self.seat(bot.seat, Some(name), deck, Some(bot)).await
    }

    /// Empties `seat` of the lobby: its connection is closed, its `Ready` taken back and the table
    /// told. False, and nothing changed, once the game runs.
    pub(crate) async fn vacate(&self, seat: PlayerId) -> Result<bool, GameClosed> {
        let emptied = self.seat(seat, None, None, None).await?;
        if emptied {
            // Whoever takes the seat next starts with their own setting.
            self.seats.hide_hand(seat, false);
        }
        Ok(emptied)
    }

    async fn seat(
        &self,
        seat: PlayerId,
        name: Option<String>,
        deck: Option<ChosenDeck>,
        bot: Option<BotSeat>,
    ) -> Result<bool, GameClosed> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(Command::Seat {
                seat,
                name,
                deck,
                bot,
                reply,
            })
            .await
            .map_err(|_| GameClosed)?;
        answer.await.map_err(|_| GameClosed)
    }

    /// Sets the deck `seat` plays while the game is in its lobby and tells the table. The actor
    /// decides in its own order of commands, so a deck and a `Ready` of one seat have one winner.
    pub(crate) async fn choose_deck(
        &self,
        seat: PlayerId,
        deck: ChosenDeck,
    ) -> Result<Result<SeatDeck, DeckRefusal>, GameClosed> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(Command::Deck { seat, deck, reply })
            .await
            .map_err(|_| GameClosed)?;
        answer.await.map_err(|_| GameClosed)
    }

    /// Sets the teams of the lobby and tells the table; every seat takes Ready back.
    pub(crate) async fn set_teams(
        &self,
        teams: Option<Teams>,
    ) -> Result<Result<(), TeamsRefusal>, GameClosed> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(Command::Teams { teams, reply })
            .await
            .map_err(|_| GameClosed)?;
        answer.await.map_err(|_| GameClosed)
    }

    /// Stops the lobby from starting, because the registry is closing the game. The actor
    /// decides, in its own order of commands: true means no `Ready` has started the game and none
    /// will; false, with nothing changed, means the game runs.
    pub(crate) async fn close_lobby(&self) -> Result<bool, GameClosed> {
        self.closing(true).await
    }

    /// Lets the lobby start again after a close that could not be saved. False once the game runs.
    pub(crate) async fn reopen_lobby(&self) -> Result<bool, GameClosed> {
        self.closing(false).await
    }

    async fn closing(&self, on: bool) -> Result<bool, GameClosed> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(Command::Closing { on, reply })
            .await
            .map_err(|_| GameClosed)?;
        answer.await.map_err(|_| GameClosed)
    }

    /// Ends the game for an admin, in the actor's own order of commands: every connected seat and spectator is sent
    /// `EndedByAdmin` and the actor stops, so nothing more is played or recorded. False, with nothing changed, when
    /// the game already had a result.
    pub(crate) async fn abort(&self, reason: Option<String>) -> Result<bool, GameClosed> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(Command::Abort { reason, reply })
            .await
            .map_err(|_| GameClosed)?;
        answer.await.map_err(|_| GameClosed)
    }

    /// A copy of the running game's engine for the server bot of `seat` to search (`bots.rs`), which reads it only as
    /// its seat may, with priority handed to it when it is asked ahead of its turn;
    /// `None` while the game is in its lobby.
    pub(crate) async fn table(&self, seat: PlayerId) -> Result<Option<Box<Engine>>, GameClosed> {
        let (reply, answer) = Reply::new();
        self.commands
            .send(Command::Table { seat, reply })
            .await
            .map_err(|_| GameClosed)?;
        answer.await.map_err(|_| GameClosed)
    }

    /// The decks the seats chose; `None` for a game made without any to choose.
    pub(crate) async fn decks(&self) -> Result<Option<Arc<SeatDecks>>, GameClosed> {
        let (reply, answer) = oneshot::channel();
        self.commands
            .send(Command::Decks { reply })
            .await
            .map_err(|_| GameClosed)?;
        answer.await.map_err(|_| GameClosed)
    }

    /// Whether `seat` keeps its hand from spectators.
    pub(crate) fn hides_hand(&self, seat: PlayerId) -> bool {
        self.seats.hides_hand(seat)
    }

    /// The actor's view of the game right now.
    pub async fn status(&self) -> Result<GameStatus, GameClosed> {
        let (reply, answer) = Reply::new();
        self.commands
            .send(Command::Status { reply })
            .await
            .map_err(|_| GameClosed)?;
        answer.await.map_err(|_| GameClosed)
    }

    /// The status the actor published after its last command (without `state_hash`), not waiting for it; `None` once
    /// the actor is gone or before it published one.
    pub fn glance(&self) -> Option<GameStatus> {
        if self.commands.is_closed() {
            return None;
        }
        self.glance.borrow().clone()
    }

    /// [`GameHandle::status`] when the actor answers within `wait`, else its last published status
    /// ([`GameHandle::glance`]), so a list of games never waits on a busy table.
    pub async fn status_within(&self, wait: Duration) -> Result<GameStatus, GameClosed> {
        match tokio::time::timeout(wait, self.status()).await {
            Ok(status) => status,
            Err(_) => match self.glance() {
                Some(status) => Ok(status),
                None if self.commands.is_closed() => Err(GameClosed),
                None => self.status().await,
            },
        }
    }
}
