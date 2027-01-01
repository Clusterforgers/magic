//! The game actor: one task per game owns the engine, the store handle and every seat's queue.
//!
//! Clients never touch the engine. They send [`ClientMessage`]s through a [`GameHandle`] and read
//! [`ServerMessage`]s from a bounded queue, so a slow or vanished client can never stall a game.

use std::sync::Arc;
use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_engine::Decision;
use mtg_engine::error::SetupError;
use mtg_engine::{Engine, EngineError, GameSetup};
use mtg_protocol::chat::ChatWho;
use mtg_protocol::{
    AskingView, CardsSeen, ClientMessage, ErrorCode, KeptViews, PROTOCOL_VERSION, ServerMessage,
    Stop,
};
use thiserror::Error;
use tokio::sync::{mpsc, watch};

use crate::game_id::GameId;
use crate::game_pool::{GamePool, GameWork, Outcome, WorkLimits};
use crate::handle::{Command, Commands, GameHandle, GameStatus, JoinError};
use crate::move_times::MoveTimes;
use crate::pace::Pace;
use crate::presence::{self, Presence};
use crate::preview::PreviewLimits;
use crate::recorder::Recorder;
use crate::running::{Halt, Rejection, Running, count};
use crate::seat_deck::SeatDecks;
use crate::seats::Seats;
use crate::stops::Stops;
use crate::store::{EventStore, StoreError};
use crate::table::{self, Reply, Task, Ticket};
use crate::talk::{Room, Talk};
use crate::yields::Yields;

/// Tunables of one game actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameConfig {
    /// Messages a seat's queue holds before that client is dropped (never less than [`crate::MIN_QUEUE`]).
    pub seat_queue: usize,
    /// Client messages that may wait for the actor before senders have to wait.
    pub command_queue: usize,
    /// Auto-pass and the response clocks.
    pub pace: Pace,
    /// Whether the cards of a game are worded as it begins (`words_ahead`).
    pub words_ahead: bool,
    /// The key pages ask KLIPY for GIFs with (`KLIPY_KEY`); without one there are no GIFs.
    pub gif_key: Option<&'static str>,
}

impl Default for GameConfig {
    fn default() -> Self {
        GameConfig {
            seat_queue: 256,
            command_queue: 64,
            pace: Pace::default(),
            words_ahead: false,
            gif_key: None,
        }
    }
}

/// Why a game could not be started or resumed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StartError {
    /// The setup is not playable.
    #[error("invalid game setup: {0}")]
    Setup(#[from] SetupError),
    /// The stored log does not replay.
    #[error("the stored game cannot be rebuilt: {0}")]
    Engine(#[from] EngineError),
    /// The store failed.
    #[error("store failed: {0}")]
    Store(#[from] StoreError),
    /// Rebuilding the game takes longer than the server waits ([`WorkLimits::limit`]).
    #[error("rebuilding the stored game takes too long")]
    TooLong,
    /// The engine panicked while the game was rebuilt.
    #[error("resuming failed: {0}")]
    Failed(String),
}

/// How many times the limit of a move the rebuilding of a stored game may take, since no table waits for it.
pub(crate) const RESUME_LIMITS: u32 = 4;

/// The threads of a game made without a server: a pool of its own.
fn own_pool(id: GameId) -> GameWork {
    GamePool::new(WorkLimits::default()).for_game(id)
}

/// Starts a game in its lobby; it begins once every seat has joined and sent `Ready`.
pub fn spawn_game<S: EventStore>(
    id: GameId,
    setup: GameSetup,
    store: S,
) -> Result<GameHandle, StartError> {
    spawn_game_with(id, setup, store, GameConfig::default())
}

/// Like [`spawn_game`] with explicit tunables.
pub fn spawn_game_with<S: EventStore>(
    id: GameId,
    setup: GameSetup,
    store: S,
    config: GameConfig,
) -> Result<GameHandle, StartError> {
    spawn_recorded(id, setup, store, config, None, own_pool(id))
}

/// Like [`spawn_game_with`] for a game that computes on the threads of `pool`.
pub fn spawn_game_on<S: EventStore>(
    id: GameId,
    setup: GameSetup,
    store: S,
    config: GameConfig,
    pool: &GamePool,
) -> Result<GameHandle, StartError> {
    spawn_recorded(id, setup, store, config, None, pool.for_game(id))
}

/// Starts a lobby whose milestones (joins, start, end) are written to `recorder`; its seats are called "Seat N".
pub(crate) fn spawn_recorded<S: EventStore>(
    id: GameId,
    setup: GameSetup,
    store: S,
    config: GameConfig,
    recorder: Option<Recorder>,
    work: GameWork,
) -> Result<GameHandle, StartError> {
    spawn_named(id, setup, store, config, recorder, Vec::new(), None, work)
}

/// Like [`spawn_recorded`] with the names the lobby lists for the seats (a missing one becomes "Seat N")
/// and, for a game made from a recipe, the decks its seats play: with them a seat cannot press
/// Ready until it has a deck, and the lobby tells the table which.
// Each argument is one part of a game the registry or a test hands over; a struct would only name them twice.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_named<S: EventStore>(
    id: GameId,
    setup: GameSetup,
    store: S,
    config: GameConfig,
    recorder: Option<Recorder>,
    names: Vec<String>,
    decks: Option<SeatDecks>,
    work: GameWork,
) -> Result<GameHandle, StartError> {
    let store = Arc::new(store);
    spawn_shared(id, setup, store, config, recorder, names, decks, work)
}

/// [`spawn_named`] over a store its caller holds too.
#[allow(clippy::too_many_arguments)]
fn spawn_shared<S: EventStore>(
    id: GameId,
    setup: GameSetup,
    store: Arc<S>,
    config: GameConfig,
    recorder: Option<Recorder>,
    names: Vec<String>,
    decks: Option<SeatDecks>,
    work: GameWork,
) -> Result<GameHandle, StartError> {
    // The lobby's teams may be a draft (`Lobby::set_teams`), which only the start checks whole.
    let mut setup = setup;
    let draft = setup.house_rules.teams.take();
    setup.validate()?;
    setup.house_rules.teams = draft;
    let seats = setup.players.len();
    let phase = Phase::Lobby {
        ready: vec![false; seats],
        names: seat_names(names.clone(), seats),
    };
    Ok(launch(
        id, setup, store, config, phase, recorder, names, decks, work,
    ))
}

/// `names` cut or filled up with "Seat N" to exactly `seats` entries.
fn seat_names(mut names: Vec<String>, seats: usize) -> Vec<String> {
    names.truncate(seats);
    while names.len() < seats {
        names.push(format!("Seat {}", names.len() + 1));
    }
    names
}

/// Rebuilds a game from its stored log and runs it, waiting for its players to reconnect.
///
/// A game with nothing stored never started, so it returns to its lobby.
pub async fn resume_game<S: EventStore>(
    store: S,
    id: GameId,
    setup: GameSetup,
) -> Result<GameHandle, StartError> {
    resume_game_with(store, id, setup, GameConfig::default()).await
}

/// Like [`resume_game`] with explicit tunables.
pub async fn resume_game_with<S: EventStore>(
    store: S,
    id: GameId,
    setup: GameSetup,
    config: GameConfig,
) -> Result<GameHandle, StartError> {
    // Boxed: the rebuilt engine makes the future large (clippy::large_futures at every caller).
    Box::pin(resume_recorded(store, id, setup, config, None)).await
}

/// Like [`resume_game_with`], writing the game's milestones to `recorder`.
pub(crate) async fn resume_recorded<S: EventStore>(
    store: S,
    id: GameId,
    setup: GameSetup,
    config: GameConfig,
    recorder: Option<Recorder>,
) -> Result<GameHandle, StartError> {
    let work = own_pool(id);
    resume_named(store, id, setup, config, recorder, Vec::new(), None, work).await
}

/// Like [`resume_recorded`]; a game with nothing stored returns to a lobby that lists `names` (nobody
/// is ready in it) and plays `decks`. The game is rebuilt on the threads of `work`.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn resume_named<S: EventStore>(
    store: S,
    id: GameId,
    setup: GameSetup,
    config: GameConfig,
    recorder: Option<Recorder>,
    names: Vec<String>,
    decks: Option<SeatDecks>,
    work: GameWork,
) -> Result<GameHandle, StartError> {
    let store = Arc::new(store);
    // A game with a log began long ago: the table is the one the records stored.
    let manual_play = recorder.as_ref().is_some_and(Recorder::manual_play);
    let public = decks.as_ref().map_or_default(SeatDecks::public_seats);
    let ticket = Ticket::default();
    let rebuilding = rebuild(
        Arc::clone(&store),
        id,
        setup.clone(),
        config.pace,
        ticket.clone(),
    );
    let rebuilt = work
        .patient(RESUME_LIMITS)
        .run(rebuilding, || {}, || ticket.give_up())
        .await;
    let running = match rebuilt {
        Outcome::Done(rebuilt) => rebuilt?,
        Outcome::GivenUp => return Err(StartError::TooLong),
        Outcome::Failed(error) => return Err(StartError::Failed(error)),
    };
    let Some(running) = running else {
        return spawn_shared(id, setup, store, config, recorder, names, decks, work);
    };
    let running = running
        .with_manual_play(manual_play)
        .with_public_lists(public);
    let phase = Phase::Running(Box::new(running));
    Ok(launch(
        id, setup, store, config, phase, recorder, names, None, work,
    ))
}

/// The game of `setup` as its stored log leaves it; `None` when nothing is stored.
async fn rebuild<S: EventStore>(
    store: Arc<S>,
    id: GameId,
    setup: GameSetup,
    pace: Pace,
    ticket: Ticket,
) -> Result<Option<Running>, StartError> {
    let stored = store.load(id).await?;
    if stored.is_empty() {
        return Ok(None);
    }
    let stored_len = stored.len();
    let engine = Engine::resume(setup, stored)?;
    // Rebuilding can run past the last stored decision; keep the store in step with the engine.
    let fresh = &engine.events()[stored_len..];
    if !fresh.is_empty() {
        if !ticket.save() {
            return Err(StartError::TooLong);
        }
        let saved = store.append(id, count(stored_len), fresh).await;
        ticket.saved();
        saved?;
    }
    let mut running = Running::new(engine, pace);
    running.settle(false, Halt::Ask);
    Ok(Some(running))
}

#[allow(clippy::too_many_arguments)]
fn launch<S: EventStore>(
    id: GameId,
    setup: GameSetup,
    store: Arc<S>,
    config: GameConfig,
    phase: Phase,
    recorder: Option<Recorder>,
    names: Vec<String>,
    decks: Option<SeatDecks>,
    work: GameWork,
) -> GameHandle {
    let (commands, inbox) = Commands::new(config.command_queue);
    let (glance, glanced) = watch::channel(None);
    let mut actor = Box::new(GameActor {
        id,
        store,
        room: Arc::new(Room::new(seat_names(names, setup.players.len()))),
        gif_key: config.gif_key,
        seats: Seats::new(setup.players.len(), config.seat_queue),
        previews: PreviewLimits::new(setup.players.len(), Instant::now()),
        presence: Presence::new(setup.players.len()),
        yields: Yields::new(setup.players.len()),
        stops: Stops::with_mode(setup.players.len(), config.pace.mode())
            .with_teams(setup.house_rules.teams.as_ref()),
        pace: config.pace,
        setup: Arc::new(setup),
        phase,
        closing: false,
        recorder,
        decks: decks.map(Arc::new),
        take_backs: crate::take_backs::TakeBacks::default(),
        go_backs: crate::go_backs::GoBacks::default(),
        choice_times: crate::choice_times::ChoiceTimes::default(),
        times: MoveTimes::default(),
        views: KeptViews::default(),
        cards_told: None,
        ticket: Ticket::default(),
        asked: Vec::new(),
        words_ahead: config.words_ahead,
    });
    if matches!(actor.phase, Phase::Running(_)) {
        actor.word_ahead();
    }
    let status = actor.status(false);
    glance.send_replace(Some(status));
    let seats = actor.seats.clone();
    tokio::spawn(table::play(actor, inbox, glance, work));
    GameHandle::new(id, commands, glanced, seats)
}

/// Where the game is in its life.
#[derive(Debug)]
pub(crate) enum Phase {
    /// Collecting joins and readiness; the engine does not exist yet. `names` and `ready` are per seat.
    Lobby {
        ready: Vec<bool>,
        names: Vec<String>,
    },
    /// The game is on (or over, once it has a result).
    Running(Box<Running>),
}

/// The actor can no longer trust its own state and must stop.
#[derive(Debug)]
pub(crate) struct Fatal;

pub(crate) struct GameActor<S> {
    pub(crate) id: GameId,
    pub(crate) store: Arc<S>,
    pub(crate) setup: Arc<GameSetup>,
    pub(crate) seats: Seats,
    /// What players and spectators said to each other.
    pub(crate) room: Arc<Room>,
    /// The key pages ask KLIPY for GIFs with ([`GameConfig::gif_key`]).
    pub(crate) gif_key: Option<&'static str>,
    /// How fast each seat may ask for previews.
    pub(crate) previews: PreviewLimits,
    /// How fast the game moves (settings shared by every seat).
    pub(crate) pace: Pace,
    /// Per seat: the priority it asked the server to pass for it (`Yield`). Never stored, so a resumed game has none.
    pub(crate) yields: Yields,
    /// Per seat: the stops and Full Control mode it set (auto-pass off is the `Held` mode). Never stored, so a resumed
    /// game starts every seat at the server default mode with no stop; kept across reconnects. Read by `windows`.
    pub(crate) stops: Stops,
    pub(crate) phase: Phase,
    /// Set while the registry closes the lobby: no `Ready` starts the game any more.
    pub(crate) closing: bool,
    /// Where a persistent game notes its milestones; `None` for a game that lives in memory only.
    pub(crate) recorder: Option<Recorder>,
    /// The deck of every seat while the game is in its lobby; `None` for a game made from a bare
    /// setup, whose seats need no choice.
    pub(crate) decks: Option<Arc<SeatDecks>>,
    /// Which seats the table was last told have a live client (see [`Presence`]).
    pub(crate) presence: Presence,
    /// The open take-back request and what each seat may take back.
    pub(crate) take_backs: crate::take_backs::TakeBacks,
    /// The passes each seat sent itself, which it may go back to.
    pub(crate) go_backs: crate::go_backs::GoBacks,
    /// How long the people at the seats take over their choices.
    pub(crate) choice_times: crate::choice_times::ChoiceTimes,
    /// The stages of the move being handled ([`MoveTimes`]), logged once its command is done.
    pub(crate) times: MoveTimes,
    /// Whether the cards are worded as the game begins.
    pub(crate) words_ahead: bool,
    /// What each viewer saw when the last move was shown, for the next one.
    pub(crate) views: KeptViews,
    /// The cards of the decks everybody has seen, as the table was last told them.
    pub(crate) cards_told: Option<Arc<CardsSeen>>,
    /// Whether the work being done may still write to the store.
    pub(crate) ticket: Ticket,
    /// What asks each decision of the last step, computed before the step was saved.
    pub(crate) asked: Vec<(Decision, Option<Box<AskingView>>)>,
}

impl<S: EventStore> GameActor<S> {
    /// The actor without the engine's log: what the loop goes back to when a task is given up.
    pub(crate) fn without_log(&self) -> GameActor<S> {
        GameActor {
            id: self.id,
            store: Arc::clone(&self.store),
            setup: Arc::clone(&self.setup),
            seats: self.seats.clone(),
            room: Arc::clone(&self.room),
            gif_key: self.gif_key,
            previews: self.previews.clone(),
            pace: self.pace,
            yields: self.yields.clone(),
            stops: self.stops.clone(),
            phase: match &self.phase {
                Phase::Lobby { ready, names } => Phase::Lobby {
                    ready: ready.clone(),
                    names: names.clone(),
                },
                Phase::Running(running) => Phase::Running(Box::new(running.without_log())),
            },
            closing: self.closing,
            recorder: self.recorder.clone(),
            decks: self.decks.clone(),
            presence: self.presence.clone(),
            take_backs: self.take_backs.clone(),
            go_backs: self.go_backs.clone(),
            choice_times: self.choice_times.clone(),
            times: MoveTimes::default(),
            views: self.views.clone(),
            cards_told: self.cards_told.clone(),
            words_ahead: self.words_ahead,
            ticket: Ticket::default(),
            asked: self.asked.clone(),
        }
    }

    /// Does one task, with what every task leaves to tell the table.
    pub(crate) async fn perform(&mut self, task: Task) -> Result<(), Fatal> {
        self.times = MoveTimes::default();
        let begun = tokio::time::Instant::now();
        let moved = !matches!(task, Task::StartUp | Task::Departures);
        match task {
            Task::StartUp => self.start_up().await?,
            Task::Command(command) => self.handle(*command).await?,
            Task::Expire => self.expire().await?,
            Task::Deferred => self.apply_deferred().await?,
            Task::Held => self.play_held().await?,
            Task::Departures => {}
        }
        if moved {
            self.times.log(self.id, begun.elapsed());
        }
        self.show_watchers();
        self.announce_departures();
        self.tell_held_passes();
        self.pause_turn_time();
        Ok(())
    }

    async fn handle(&mut self, command: Command) -> Result<(), Fatal> {
        match command {
            Command::Join { seat, reply } => self.join(seat, reply).await,
            Command::Watch { who, side, reply } => self.watch(who, side, &reply),
            Command::WatcherSays { account, talk } => self.watcher_says(account, talk),
            // What it changed is shown once the task is done ([`GameActor::perform`]).
            Command::Turned => {}
            Command::Message { seat, message } => return self.message(seat, message).await,
            Command::Bot { seat } => self.go_backs.mark_bot(seat),
            Command::TimeChoices { counts } => self.choice_times.count_into(counts),
            Command::Device { seat, device } => self.choice_times.device(seat, device),
            Command::Leave { seat } => {
                let was_here = self.seats.connected().contains(&seat);
                self.seats.detach(seat);
                if was_here {
                    self.push_roster();
                }
            }
            Command::Seat {
                seat,
                name,
                deck,
                bot,
                reply,
            } => {
                // A caller that stopped waiting needs no answer.
                let _ = reply.send(self.seat_at(seat, name, deck, bot).await);
            }
            Command::Deck { seat, deck, reply } => {
                // A caller that stopped waiting needs no answer.
                let _ = reply.send(self.choose_deck(seat, deck).await);
            }
            Command::Teams { teams, reply } => {
                // A caller that stopped waiting needs no answer.
                let _ = reply.send(self.set_teams(teams));
            }
            Command::Closing { on, reply } => {
                // A caller that stopped waiting needs no answer.
                let _ = reply.send(self.set_closing(on));
            }
            Command::Status { reply } => {
                reply.send(self.status(true));
            }
            Command::Table { seat, reply } => {
                let table = match &self.phase {
                    Phase::Running(running) => Some(Box::new(running.table_of(seat))),
                    Phase::Lobby { .. } => None,
                };
                reply.send(table);
            }
            Command::Decks { reply } => {
                // A caller that stopped waiting needs no answer.
                let _ = reply.send(self.decks.clone());
            }
            Command::Abort { reason, reply } => {
                let over = matches!(&self.phase, Phase::Running(running) if running.engine.result().is_some());
                if over {
                    // A caller that stopped waiting needs no answer.
                    let _ = reply.send(false);
                } else {
                    self.closing = true;
                    self.seats
                        .broadcast(&ServerMessage::EndedByAdmin { reason });
                    let _ = reply.send(true);
                    // Not a fault: an ended game must not play on, so the actor stops as it would on one.
                    return Err(Fatal);
                }
            }
        }
        Ok(())
    }

    async fn join(
        &mut self,
        seat: PlayerId,
        reply: Reply<Result<mpsc::Receiver<ServerMessage>, JoinError>>,
    ) {
        // Nobody holds an open seat, so no connection may take it.
        if self.seat_is_open(seat) {
            reply.send(Err(JoinError::NoSuchSeat(seat)));
            return;
        }
        // A seat that is already connected is taken over by this connection: nobody else's view of the table changes.
        let takeover = self.seats.connected().contains(&seat);
        let Some(inbox) = self.seats.attach(seat) else {
            reply.send(Err(JoinError::NoSuchSeat(seat)));
            return;
        };
        self.choice_times.joined(seat);
        if let Phase::Running(running) = &mut self.phase {
            running.comes_back(seat, &self.stops, &self.yields);
        }
        let welcome = ServerMessage::Welcome {
            protocol_version: PROTOCOL_VERSION,
            game: self.id.to_string(),
            player: seat,
            seats: u32::try_from(self.seats.len()).unwrap_or(u32::MAX),
            auto_pass: self.stops.auto_pass(seat),
            yielding: self.yields.get(seat),
            stops: self.stops.stops(seat),
            full_control: self.stops.full_control(seat),
            end_turn_by_hand: self.stops.end_turn_by_hand(seat),
            auto_choices: self.stops.auto_choices(seat),
            auto_yields: self.stops.auto_yields(seat),
            auto_skips: self.stops.auto_skips(seat),
        };
        self.seats.send(seat, welcome);
        self.sync(seat);
        self.tell_joiner(seat);
        self.tell_joiner_spectators(seat);
        self.tell_joiner_chat(seat);
        if takeover {
            self.send_roster(seat);
        } else {
            self.push_roster();
        }
        reply.send(Ok(inbox));
        // After the reply, so the client never waits for the database.
        if let Some(recorder) = &mut self.recorder {
            recorder.joined(seat).await;
        }
    }

    /// Stops the running turn's count while no seat is connected; every change of connection passes the loop first.
    fn pause_turn_time(&mut self) {
        let nobody = self.seats.connected().is_empty();
        if let Phase::Running(running) = &mut self.phase {
            running.pause_turn_time(nobody);
        }
    }

    /// Queues a snapshot, the seat's pending decision and the result for a game that is running.
    fn sync(&mut self, seat: PlayerId) {
        // One who watches is shown the side they watch from, once the task is done.
        if self.seats.show_again(seat) {
            return;
        }
        if let Phase::Running(running) = &self.phase {
            let connected = self.seats.connected();
            for mut message in running.sync_messages(seat) {
                if let ServerMessage::Snapshot { state, .. } = &mut message {
                    presence::stamp(&mut state.table, &connected);
                }
                self.seats.send(seat, message);
            }
            if running.holds_pass(seat) {
                self.seats
                    .send(seat, ServerMessage::PassHeld { held: true });
            }
            if let Some(seen) = self.cards_seen() {
                self.seats.send(seat, seen);
            }
            self.take_back_sync(seat);
            self.go_back_sync(seat);
        }
    }

    async fn message(&mut self, seat: PlayerId, message: ClientMessage) -> Result<(), Fatal> {
        if seat.index() >= self.seats.len() {
            return Ok(()); // no such seat, so nowhere to send a reply
        }
        if self.seat_is_open(seat) {
            return Ok(()); // nobody holds the seat, so nobody to answer
        }
        match message {
            ClientMessage::Join { .. } => self.refuse(
                seat,
                Rejection::new(ErrorCode::BadMessage, "join through the game handle"),
            ),
            ClientMessage::WatchFrom { side } => self.look_from(seat, side),
            ClientMessage::HideHand { .. } => self.hand_hidden(seat).await,
            ClientMessage::Chat { text, calls } => {
                self.say(ChatWho::Seat(seat), Talk::Line { text, calls });
            }
            ClientMessage::ChatGif { gif } => self.say(ChatWho::Seat(seat), Talk::Gif(gif)),
            ClientMessage::ChatReact { line, emoji, on } => {
                self.say(ChatWho::Seat(seat), Talk::OnLine { line, emoji, on });
            }
            ClientMessage::TableReact { emoji, about } => {
                self.say(ChatWho::Seat(seat), Talk::ToTable { emoji, about });
            }
            ClientMessage::Consult { to, advice } => self.consult(seat, to, advice),
            ClientMessage::Ready => return self.ready(seat).await,
            ClientMessage::NotReady => self.not_ready(seat),
            ClientMessage::Answer { decision, answer } => {
                return self.timed_answer(seat, decision, answer, false).await;
            }
            ClientMessage::AnswerSame { decision, answer } => {
                return self.timed_answer(seat, decision, answer, true).await;
            }
            ClientMessage::Preview { decision, answer } => self.preview(seat, decision, &answer),
            ClientMessage::Concede => return self.concede(seat).await,
            ClientMessage::Manual { action } => {
                self.end_through_yield(seat);
                return self.manual(seat, action).await;
            }
            ClientMessage::AutoPass { enabled } => return self.set_auto_pass(seat, enabled).await,
            ClientMessage::Yield { until } => return self.set_yield(seat, until).await,
            ClientMessage::CancelYield => self.cancel_yield(seat),
            ClientMessage::SetStop {
                side,
                step,
                on,
                keep,
            } => return self.set_stop(seat, Stop { side, step, keep }, on).await,
            ClientMessage::FullControl { mode } => return self.set_full_control(seat, mode).await,
            ClientMessage::EndTurnByHand { on } => {
                return self.set_end_turn_by_hand(seat, on).await;
            }
            ClientMessage::AutoChoices { choices } => {
                return self.set_auto_choices(seat, choices).await;
            }
            ClientMessage::AutoYield { object } => {
                return self.set_auto_yield(seat, object).await;
            }
            ClientMessage::ClearAutoYield { ability } => {
                return self.clear_auto_yield(seat, ability).await;
            }
            ClientMessage::LoadAutoYields { yields } => {
                return self.load_auto_yields(seat, yields).await;
            }
            ClientMessage::AutoSkip { rule } => {
                return self.set_auto_skip(seat, rule).await;
            }
            ClientMessage::CancelAutoSkip { rule } => {
                return self.cancel_auto_skip(seat, rule).await;
            }
            ClientMessage::TakeBack => {
                self.end_through_yield(seat);
                return self.ask_take_back(seat).await;
            }
            ClientMessage::TakeBackVote { approve } => {
                return self.vote_take_back(seat, approve).await;
            }
            ClientMessage::GoBack => {
                self.end_through_yield(seat);
                return self.go_back(seat).await;
            }
            ClientMessage::GoBackVote { approve } => {
                return self.vote_go_back(seat, approve).await;
            }
            ClientMessage::CancelGoBack => self.cancel_go_back(seat),
            ClientMessage::TakeBackPass => self.take_back_pass(seat),
            ClientMessage::Resync => match self.phase {
                Phase::Running(_) => self.sync(seat),
                Phase::Lobby { .. } => self.refuse(seat, not_started()),
            },
        }
        Ok(())
    }

    pub(crate) fn refuse(&mut self, seat: PlayerId, rejection: Rejection) {
        self.seats.send(seat, rejection.into_message());
    }

    /// The actor's bookkeeping; the state hash only when `hashed`, since it hashes the whole state.
    pub(crate) fn status(&mut self, hashed: bool) -> GameStatus {
        let connected = self.seats.connected();
        let manual_play = self.manual_play();
        let commanders = self.listed_commanders();
        match &self.phase {
            Phase::Lobby { ready, names } => GameStatus {
                commanders,
                manual_play,
                started: false,
                events: 0,
                state_hash: None,
                waiting_on: None,
                result: None,
                connected,
                ready: ready
                    .iter()
                    .enumerate()
                    .filter(|(_, ready)| **ready)
                    .map(|(seat, _)| PlayerId::from_index(seat))
                    .collect(),
                open: names
                    .iter()
                    .enumerate()
                    .filter(|(_, name)| name.is_empty())
                    .map(|(seat, _)| PlayerId::from_index(seat))
                    .collect(),
            },
            Phase::Running(running) => GameStatus {
                commanders,
                manual_play,
                started: true,
                events: count(running.engine.events().len()),
                state_hash: hashed.then(|| running.engine.state_hash()),
                waiting_on: running.waiting_on(),
                result: running.engine.result(),
                connected,
                // The game began because every seat was ready (a resumed one began the same way).
                ready: (0..self.seats.len()).map(PlayerId::from_index).collect(),
                // A game cannot begin with a seat open.
                open: Vec::new(),
            },
        }
    }
}

/// The refusal for anything that needs a running game.
pub(crate) fn not_started() -> Rejection {
    Rejection::new(ErrorCode::BadMessage, "the game has not started")
}
