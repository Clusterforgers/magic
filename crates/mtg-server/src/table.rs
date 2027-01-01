//! The loop of a game: it waits for the next thing to do on the runtime and has the actor do it on the game pool
//! ([`crate::game_pool`]), one at a time.
//!
//! The actor goes to the pool's thread whole. A light copy of it stays here, and when the work passes the limit the game
//! goes on from the copy while the thread keeps the lost one, whose seats and store are closed to it.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use mtg_core::ids::PlayerId;
use mtg_protocol::{ClientMessage, DecisionId, ErrorCode, ServerMessage, WorkStage};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use crate::actor::{Fatal, GameActor, Phase, RESUME_LIMITS};
use crate::game_pool::{GameWork, Outcome};
use crate::handle::{Command, GameStatus, JoinError, Sent};
use crate::running::Rejection;
use crate::store::EventStore;
use crate::watching::Watch;

/// How long the table waits before it answers again for a seat whose clock ran out while that answer took too long.
const ANSWER_AGAIN: Duration = Duration::from_secs(60);

/// What the seat whose move was given up is told.
const TOO_LONG: &str =
    "The table could not finish that move in time, so it was taken back. Try something else.";
/// What a seat is told whose move failed on the server.
const FAILED: &str = "The server failed on that move, so it was taken back. Try something else.";
/// What a seat is told while given-up moves of the game still run.
const STILL_BUSY: &str = "The table is still busy with an earlier move. Try again in a moment.";
/// What a seat is told once the log of the game is as long as a game's may be ([`WorkLimits::events`]).
pub(crate) const FULL: &str = "This game has grown as large as the table can hold. Take back a play, go back a step or concede; \
     nothing else goes on.";

/// The answer to a caller that waits, which the loop can still give when the work that owes it is given up.
#[derive(Debug)]
pub(crate) struct Reply<T>(Arc<Mutex<Option<oneshot::Sender<T>>>>);

impl<T> Clone for Reply<T> {
    fn clone(&self) -> Self {
        Reply(Arc::clone(&self.0))
    }
}

impl<T> Reply<T> {
    /// A reply and where its caller waits for it.
    pub(crate) fn new() -> (Reply<T>, oneshot::Receiver<T>) {
        let (sender, answer) = oneshot::channel();
        (Reply(Arc::new(Mutex::new(Some(sender)))), answer)
    }

    /// Answers the caller, once: a later answer, and a caller that stopped waiting, are ignored.
    pub(crate) fn send(&self, answer: T) {
        let sender = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(sender) = sender {
            let _ = sender.send(answer);
        }
    }
}

/// Whether a work may still write to the store, shared by its thread and the loop that may give it up.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ticket(Arc<AtomicU8>);

impl Ticket {
    /// A write is on its way.
    const SAVING: u8 = 1;
    /// Some write was begun.
    const WROTE: u8 = 2;
    /// The work was given up.
    const GIVEN_UP: u8 = 4;

    /// Begins a write; false once the work was given up. Until [`saved`](Ticket::saved) it cannot be.
    pub(crate) fn save(&self) -> bool {
        self.change(|state| {
            (state & Ticket::GIVEN_UP == 0).then_some(state | Ticket::SAVING | Ticket::WROTE)
        })
    }

    /// The write is over, whether it succeeded or not.
    pub(crate) fn saved(&self) {
        self.change(|state| Some(state & !Ticket::SAVING));
    }

    /// Gives the work up, so it writes no more; false while it writes.
    pub(crate) fn give_up(&self) -> bool {
        self.change(|state| (state & Ticket::SAVING == 0).then_some(state | Ticket::GIVEN_UP))
    }

    /// Whether the work may have written to the store.
    fn wrote(&self) -> bool {
        self.0.load(Ordering::SeqCst) & Ticket::WROTE != 0
    }

    fn change(&self, to: impl FnMut(u8) -> Option<u8>) -> bool {
        self.0
            .try_update(Ordering::SeqCst, Ordering::SeqCst, to)
            .is_ok()
    }
}

/// One thing the actor does on the pool.
#[derive(Debug)]
pub(crate) enum Task {
    /// Settles what the start or the stored log left pending.
    StartUp,
    /// Handles what a handle asked.
    Command(Box<Command>),
    /// Answers for a clock that ran out.
    Expire,
    /// Applies the oldest manual action a replacement question held back.
    Deferred,
    /// Makes the play a seat gave before it held priority.
    Held,
    /// Tells the table of clients that hung up.
    Departures,
}

/// Who waits for a task, to be told when it is given up.
enum Waiting {
    Nobody,
    /// The seat whose message it is.
    Seat(PlayerId),
    /// The seat that asked for the forecast of an answer.
    Preview(PlayerId, DecisionId),
    Join(Reply<Result<mpsc::Receiver<ServerMessage>, JoinError>>),
    Watch(Reply<Result<Watch, JoinError>>),
    Status(Reply<GameStatus>),
    Table(Reply<Option<Box<mtg_engine::Engine>>>),
}

impl Task {
    fn waiting(&self) -> Waiting {
        let Task::Command(command) = self else {
            return Waiting::Nobody;
        };
        match &**command {
            Command::Join { reply, .. } => Waiting::Join(reply.clone()),
            Command::Watch { reply, .. } => Waiting::Watch(reply.clone()),
            Command::Status { reply } => Waiting::Status(reply.clone()),
            Command::Table { reply, .. } => Waiting::Table(reply.clone()),
            Command::Message {
                seat,
                message: ClientMessage::Preview { decision, .. },
            } => Waiting::Preview(*seat, *decision),
            Command::Message { seat, .. } => Waiting::Seat(*seat),
            _ => Waiting::Nobody,
        }
    }

    /// The task in the log.
    fn name(&self) -> &'static str {
        match self {
            Task::StartUp => "start",
            Task::Command(command) => match **command {
                Command::Join { .. } | Command::Watch { .. } => "join",
                Command::Message { .. } => "message",
                _ => "request",
            },
            Task::Expire => "clock",
            Task::Deferred => "manual action",
            Task::Held => "held play",
            Task::Departures => "departures",
        }
    }

    /// Whether the task may compute on the engine, so it is refused unheard while the game is overrun.
    fn computes(&self) -> bool {
        match self {
            Task::Command(command) => match &**command {
                Command::Message { message, .. } => !matches!(
                    message,
                    ClientMessage::Chat { .. }
                        | ClientMessage::HideHand { .. }
                        | ClientMessage::ChatGif { .. }
                        | ClientMessage::ChatReact { .. }
                        | ClientMessage::TableReact { .. }
                        | ClientMessage::Consult { .. }
                        | ClientMessage::NotReady
                        | ClientMessage::CancelYield
                        | ClientMessage::CancelGoBack
                        | ClientMessage::TakeBackPass
                        | ClientMessage::Concede
                ),
                Command::Table { .. } => true,
                _ => false,
            },
            Task::Expire | Task::Deferred | Task::Held => true,
            Task::StartUp | Task::Departures => false,
        }
    }

    /// Whether the task makes the log longer without an end: an answer, a clock's own, a manual action. Taking back, going
    /// back and conceding stay open to a full game.
    fn plays_on(&self) -> bool {
        match self {
            Task::Command(command) => matches!(
                **command,
                Command::Message {
                    message: ClientMessage::Answer { .. }
                        | ClientMessage::AnswerSame { .. }
                        | ClientMessage::Manual { .. }
                        | ClientMessage::AutoPass { .. }
                        | ClientMessage::Yield { .. }
                        | ClientMessage::EndTurnByHand { .. },
                    ..
                }
            ),
            Task::Expire | Task::Deferred | Task::Held => true,
            Task::StartUp | Task::Departures => false,
        }
    }

    /// Whether the task lets a client see the table or leave the game, which an overrun game still allows for a while.
    fn comes_or_goes(&self) -> bool {
        let Task::Command(command) = self else {
            return false;
        };
        matches!(
            **command,
            Command::Join { .. }
                | Command::Watch { .. }
                | Command::Message {
                    message: ClientMessage::Concede,
                    ..
                }
        )
    }
}

impl Waiting {
    /// Tells whoever waits that the task was refused for `reason`; `status` is the last one published.
    fn refuse<S: EventStore>(
        self,
        actor: &mut GameActor<S>,
        reason: &str,
        status: Option<GameStatus>,
    ) {
        match self {
            Waiting::Nobody => {}
            Waiting::Seat(seat) => {
                actor.refuse(seat, Rejection::new(ErrorCode::Unfinished, reason));
            }
            Waiting::Preview(seat, decision) => actor.seats.send(
                seat,
                ServerMessage::Forecast {
                    decision,
                    forecast: None,
                    changes: Vec::new(),
                },
            ),
            Waiting::Join(reply) => reply.send(Err(JoinError::Busy)),
            Waiting::Watch(reply) => reply.send(Err(JoinError::Busy)),
            Waiting::Status(reply) => {
                if let Some(status) = status {
                    reply.send(status);
                }
            }
            Waiting::Table(reply) => reply.send(None),
        }
    }
}

/// Runs a game until every handle is gone or it can no longer trust its own state.
pub(crate) async fn play<S: EventStore>(
    mut actor: Box<GameActor<S>>,
    mut inbox: mpsc::Receiver<Sent>,
    glance: watch::Sender<Option<GameStatus>>,
    work: GameWork,
) {
    let seats = actor.seats.clone();
    let mut next = Some(Task::StartUp);
    let mut early = None;
    loop {
        let task = match next.take() {
            Some(task) => task,
            None => match actor.next_task(&mut inbox, &mut early).await {
                Some(task) => task,
                None => break,
            },
        };
        if (task.computes() && work.overrun()) || (task.comes_or_goes() && work.overrun_twice()) {
            turn_away(&mut actor, task, &glance, STILL_BUSY);
            continue;
        }
        if task.plays_on() && actor.events() >= work.most_events() {
            tracing::warn!(game = %actor.id, events = actor.events(), "a game is full; it takes no more plays");
            turn_away(&mut actor, task, &glance, FULL);
            continue;
        }
        let Some((back, status)) = carry_out(actor, task, &work, &glance).await else {
            break;
        };
        actor = back;
        glance.send_if_modified(|held| {
            let news = held.as_ref() != Some(&status);
            if news {
                *held = Some(status);
            }
            news
        });
        if actor.has_deferred() {
            next = Some(Task::Deferred);
        } else if actor.has_held() {
            next = Some(Task::Held);
        }
    }
    // A lost thread may still hold the seats, so the clients would not see the end.
    seats.close();
}

/// Refuses `task` unheard for `reason`: given-up works of the game still hold threads, or its log is full.
fn turn_away<S: EventStore>(
    actor: &mut GameActor<S>,
    task: Task,
    glance: &watch::Sender<Option<GameStatus>>,
    reason: &str,
) {
    match task {
        Task::Expire => actor.answer_later(ANSWER_AGAIN),
        Task::Deferred => {
            if let Some(seat) = actor.drop_deferred() {
                Waiting::Seat(seat).refuse(actor, reason, None);
            }
        }
        Task::Held => {
            if let Some(seat) = actor.drop_held() {
                Waiting::Seat(seat).refuse(actor, reason, None);
                actor.ask_again_of(seat);
            }
        }
        task => {
            let status = glance.borrow().clone();
            let waiting = task.waiting();
            let seat = match &waiting {
                Waiting::Seat(seat) => Some(*seat),
                _ => None,
            };
            waiting.refuse(actor, reason, status);
            // Its prompt closed with the answer it sent.
            if let Some(seat) = seat {
                actor.ask_again_of(seat);
            }
        }
    }
}

/// Has `actor` do `task` on the pool and returns it with its status; a task that is given up or fails leaves the game
/// where it was before. `None` when the game must stop.
async fn carry_out<S: EventStore>(
    mut actor: Box<GameActor<S>>,
    task: Task,
    work: &GameWork,
    glance: &watch::Sender<Option<GameStatus>>,
) -> Option<(Box<GameActor<S>>, GameStatus)> {
    let kept = Kept {
        events: actor.events(),
        actor: Box::new(actor.without_log()),
    };
    let (waiting, name) = (task.waiting(), task.name());
    let (expires, deferred) = (matches!(task, Task::Expire), matches!(task, Task::Deferred));
    let held = matches!(task, Task::Held);
    let ticket = Ticket::default();
    actor.ticket = ticket.clone();
    let seats = actor.seats.clone();
    let begun = Instant::now();
    let mut told = false;
    let outcome = work
        .run(
            async move {
                let done = actor.perform(task).await;
                let status = actor.status(false);
                (actor, status, done)
            },
            || {
                told = true;
                seats.broadcast(&working(WorkStage::Started));
            },
            || ticket.give_up(),
        )
        .await;
    let (game, reason) = match outcome {
        Outcome::Done((actor, status, Ok(()))) => {
            if told {
                seats.broadcast(&working(WorkStage::Done));
            }
            return Some((actor, status));
        }
        Outcome::Done((_, _, Err(Fatal))) => return None,
        Outcome::GivenUp => (kept.actor.id, TOO_LONG),
        Outcome::Failed(error) => {
            tracing::error!(game = %kept.actor.id, task = name, %error, "a game's work failed");
            (kept.actor.id, FAILED)
        }
    };
    let wrote = ticket.wrote();
    tracing::error!(%game, task = name, wrote, "a game's work was given up; the game goes back to the state before it");
    let seats = seats.take_over();
    // Reading the log back and, when the work had saved, rebuilding from it is work like any other.
    let ticket = Ticket::default();
    let (back, may_give_up) = (
        kept.bring_back(seats.clone(), wrote, ticket.clone()),
        || ticket.give_up(),
    );
    let Outcome::Done(Some(mut actor)) = work
        .patient(RESUME_LIMITS)
        .run(back, || {}, may_give_up)
        .await
    else {
        tracing::error!(%game, "a game could not be brought back; it stops until the next start");
        return None;
    };
    seats.broadcast(&working(if wrote {
        WorkStage::Done
    } else {
        WorkStage::GaveUp
    }));
    let seat = if deferred {
        actor.drop_deferred()
    } else if held {
        actor.drop_held()
    } else {
        None
    };
    let waiting = seat.map_or(waiting, Waiting::Seat);
    if !wrote {
        waiting.refuse(&mut actor, reason, glance.borrow().clone());
        actor.give_back(begun.elapsed());
        if expires {
            actor.answer_later(ANSWER_AGAIN);
        }
        actor.ask_again();
    }
    let status = actor.status(false);
    Some((actor, status))
}

/// The message that tells the table how far the work on a move is.
fn working(stage: WorkStage) -> ServerMessage {
    ServerMessage::Working { stage }
}

/// What the loop keeps of the actor while a task runs.
struct Kept<S> {
    /// The actor with the engine's log left out.
    actor: Box<GameActor<S>>,
    /// How many events that log holds.
    events: usize,
}

impl<S: EventStore> Kept<S> {
    /// The actor as it was, with the log from the store; when the lost work `wrote`, the game goes on from the log and
    /// every client is shown the table again. `None` when the log cannot be had.
    async fn bring_back(
        self,
        seats: crate::seats::Seats,
        wrote: bool,
        ticket: Ticket,
    ) -> Option<Box<GameActor<S>>> {
        let Kept { mut actor, events } = self;
        actor.seats = seats;
        actor.ticket = ticket;
        if !wrote && actor.in_lobby() {
            return Some(actor);
        }
        let log = match actor.store.load(actor.id).await {
            Ok(log) => log,
            Err(error) => {
                tracing::error!(game = %actor.id, %error, "the log of a game could not be read back");
                return None;
            }
        };
        if !wrote && log.len() == events {
            actor.regain(log);
            return Some(actor);
        }
        match actor.go_on_from(log, events).await {
            Ok(()) => Some(actor),
            Err(error) => {
                tracing::error!(game = %actor.id, %error, "a game could not be rebuilt from its log");
                None
            }
        }
    }
}

impl<S: EventStore> GameActor<S> {
    /// Waits for the next thing to do: a command, a clock that runs out or a client that hung up; `None` once every
    /// handle is gone. What came first is done first, however long the table was busy: a command sent once a clock had
    /// run out waits in `early` until that clock is dealt with, so no flood of commands holds a clock up.
    async fn next_task(
        &mut self,
        inbox: &mut mpsc::Receiver<Sent>,
        early: &mut Option<Sent>,
    ) -> Option<Task> {
        let due = self.due();
        let clock = async {
            match due {
                Some(due) => tokio::time::sleep_until(due).await,
                None => std::future::pending().await,
            }
        };
        if early.is_none() {
            // Biased: a command already waiting may have been sent before the clock ran out.
            *early = tokio::select! {
                biased;
                sent = inbox.recv() => Some(sent?),
                // A client that hung up without a word closed its queue: the lobby, or the table that plays, hears of
                // it as of a `Leave`.
                () = self.seats.client_gone() => return Some(Task::Departures),
                () = clock => return Some(Task::Expire),
            };
        }
        let sent = early.take_if(|sent| due.is_none_or(|due| sent.at < due));
        Some(sent.map_or(Task::Expire, |sent| Task::Command(Box::new(sent.command))))
    }

    /// How many events the engine's log holds; none in the lobby.
    fn events(&self) -> usize {
        match &self.phase {
            Phase::Running(running) => running.engine.events().len(),
            Phase::Lobby { .. } => 0,
        }
    }

    /// Gives a running game back the log it was kept without.
    fn regain(&mut self, log: Vec<mtg_engine::Event>) {
        if let Phase::Running(running) = &mut self.phase {
            running.engine = running.engine.without_log().with_log(log);
        }
    }

    fn has_deferred(&self) -> bool {
        matches!(&self.phase, Phase::Running(running) if running.has_deferred())
    }

    /// Drops the manual action that is next in line and returns its seat.
    fn drop_deferred(&mut self) -> Option<PlayerId> {
        match &mut self.phase {
            Phase::Running(running) => running.take_deferred().map(|(seat, _)| seat),
            Phase::Lobby { .. } => None,
        }
    }

    /// Gives every running clock back the time in which nobody could answer.
    fn give_back(&mut self, lost: Duration) {
        if let Phase::Running(running) = &mut self.phase {
            running.give_back(lost);
        }
    }

    /// Lets the clock that ran out run for `wait` more.
    fn answer_later(&mut self, wait: Duration) {
        if self.take_back_expired() || self.go_back_expired() {
            return;
        }
        if let Phase::Running(running) = &mut self.phase {
            running.postpone(Instant::now() + wait);
        }
        self.ask_again();
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a work that was given up never writes and one that writes is never given up, in whatever order the two come; a caller is answered once, whoever of the work and the loop answers first.
    use proptest::prelude::*;

    use super::*;

    #[derive(Debug, Clone, Copy)]
    enum Step {
        Save,
        Saved,
        GiveUp,
    }

    proptest! {
        #[test]
        fn saving_and_giving_up_exclude_each_other(
            steps in proptest::collection::vec(
                prop_oneof![Just(Step::Save), Just(Step::Saved), Just(Step::GiveUp)],
                0..12,
            )
        ) {
            let ticket = Ticket::default();
            let (mut saving, mut wrote, mut lost) = (false, false, false);
            for step in steps {
                match step {
                    // A work saves once at a time.
                    Step::Save if !saving => {
                        prop_assert_eq!(ticket.save(), !lost);
                        saving = !lost;
                        wrote |= saving;
                    }
                    Step::Saved if saving => {
                        ticket.saved();
                        saving = false;
                    }
                    Step::GiveUp => {
                        prop_assert_eq!(ticket.give_up(), !saving);
                        lost |= !saving;
                    }
                    Step::Save | Step::Saved => {}
                }
                prop_assert_eq!(ticket.wrote(), wrote);
                prop_assert!(!(saving && lost));
            }
        }
    }

    #[test]
    fn a_caller_is_answered_once() {
        let (reply, mut answer) = Reply::new();
        let second = reply.clone();
        second.send(1);
        reply.send(2);
        assert_eq!(answer.try_recv(), Ok(1));
    }
}
