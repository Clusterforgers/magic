//! Per-seat outbound queues, and one per spectator: bounded, so a slow client can never stall the game.

use std::collections::BTreeSet;
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Poll;

use mtg_core::ids::PlayerId;
use mtg_protocol::{ServerMessage, Viewer, WatcherView};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{self, Receiver, Sender};

use crate::user_id::UserId;

/// Smallest queue that still holds everything a join sends (welcome, place, snapshot, decision, game over, chat,
/// spectators, and one more).
pub const MIN_QUEUE: usize = 8;

/// Who watches a game.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Watcher {
    /// The account's name, as the players read it.
    pub name: String,
    /// The account.
    pub user: Option<UserId>,
    /// Whether it sees the table's side only, whatever side it asks for: an account that holds or held a seat.
    pub table_only: bool,
}

/// Names one spectator's connection within its game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WatchId(u64);

/// The connections of a game as one holder of the game sees them: whoever holds the game now sends and listens, and a
/// copy that was given up ([`Seats::take_over`]) reaches nobody any more, however long its thread runs on.
#[derive(Debug, Clone)]
pub(crate) struct Seats {
    shared: Arc<Mutex<Shared>>,
    /// The turn this holder took the seats in.
    turn: u64,
    len: usize,
}

#[derive(Debug)]
struct Shared {
    /// The turn of the current holder.
    turn: u64,
    lines: Lines,
    /// The seats that keep their hand from spectators. Beside the lines, since a player who hides is heard at once and
    /// not when the game's holder has time.
    hiding: Vec<bool>,
}

impl Shared {
    /// What `watcher` may see now.
    fn viewer(&self, watcher: &Line) -> Viewer {
        let side = watcher.side.filter(|_| !watcher.who.table_only);
        let hiding = self.hiding.iter().enumerate().filter(|(_, hides)| **hides);
        Viewer::spectator(
            self.hiding.len(),
            side,
            hiding.map(|(seat, _)| PlayerId::from_index(seat)),
        )
    }
}

impl Seats {
    /// `seats` empty slots whose queues hold `capacity` messages (at least [`MIN_QUEUE`]).
    pub(crate) fn new(seats: usize, capacity: usize) -> Seats {
        Seats {
            shared: Arc::new(Mutex::new(Shared {
                turn: 0,
                lines: Lines::new(seats, capacity),
                hiding: vec![false; seats],
            })),
            turn: 0,
            len: seats,
        }
    }

    fn shared(&self) -> MutexGuard<'_, Shared> {
        // A slot is set or cleared in one step, so a poisoned lock is still sound.
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What `run` finds in the lines; `T`'s default for a holder that was given up.
    fn with<T: Default>(&self, run: impl FnOnce(&mut Lines) -> T) -> T {
        let mut shared = self.shared();
        if shared.turn == self.turn {
            run(&mut shared.lines)
        } else {
            T::default()
        }
    }

    /// The seats in the hands of a new holder: every other copy reaches nobody from now on.
    pub(crate) fn take_over(&self) -> Seats {
        let mut shared = self.shared();
        shared.turn += 1;
        Seats {
            shared: Arc::clone(&self.shared),
            turn: shared.turn,
            len: self.len,
        }
    }

    /// Closes every queue, whoever holds the seats: the game is over for its clients.
    pub(crate) fn close(&self) {
        let mut shared = self.shared();
        shared.turn += 1;
        shared.lines = Lines::new(self.len, MIN_QUEUE);
    }

    /// Number of seats at the table.
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// The viewer every spectator is: the number of seats, which names no seat.
    pub(crate) fn spectator(&self) -> PlayerId {
        PlayerId::from_index(self.len)
    }

    /// Opens a queue for one more spectator, `who`, by its `number` in the chat, on `side`, holding its `welcome`; it is
    /// shown the game from there by
    /// [`Seats::take_unshown`].
    pub(crate) fn watch(
        &mut self,
        who: Watcher,
        number: Option<u32>,
        side: Option<PlayerId>,
        welcome: ServerMessage,
    ) -> (WatchId, Receiver<ServerMessage>) {
        // A holder that was given up hands out a closed queue.
        self.with(|lines| Some(lines.watch(who, number, side, welcome)))
            .unwrap_or_else(|| (WatchId(0), mpsc::channel(1).1))
    }

    /// Moves the spectator `id` to `side` (`None` for the table's); it is shown the game from there by
    /// [`Seats::take_unshown`]. Heard whoever holds the seats.
    pub(crate) fn turn_to(&self, id: WatchId, side: Option<PlayerId>) {
        let len = self.len;
        let mut shared = self.shared();
        if let Some(line) = shared.lines.watchers.iter_mut().find(|line| line.id == id) {
            line.side = side.filter(|side| side.index() < len);
        }
    }

    /// Sets whether `seat` keeps its hand from spectators, whoever holds the seats: nothing sent from now on shows a
    /// card of a seat that hides.
    pub(crate) fn hide_hand(&self, seat: PlayerId, on: bool) {
        if let Some(hides) = self.shared().hiding.get_mut(seat.index()) {
            *hides = on;
        }
    }

    /// Whether `seat` keeps its hand from spectators.
    pub(crate) fn hides_hand(&self, seat: PlayerId) -> bool {
        self.shared().hiding.get(seat.index()) == Some(&true)
    }

    /// Has the client of `seat`, which is out of the game, watch it from `side` (`None` for the table's) as a spectator
    /// called `name` does: it is shown the game from there by [`Seats::take_unshown`], and what goes to the seat itself
    /// (the chat, the state of its settings) still reaches it.
    pub(crate) fn look_from(&mut self, seat: PlayerId, name: &str, side: Option<PlayerId>) {
        self.with(|lines| lines.look_from(seat, name, side));
    }

    /// Whether the client of `seat` watches as a spectator does ([`Seats::look_from`]).
    pub(crate) fn looks_around(&self, seat: PlayerId) -> bool {
        let shared = self.shared();
        shared
            .lines
            .watchers
            .iter()
            .any(|line| line.seat == Some(seat))
    }

    /// Shows the client of `seat` the game anew if it watches; whether it does.
    pub(crate) fn show_again(&mut self, seat: PlayerId) -> bool {
        self.with(|lines| {
            let line = lines
                .watchers
                .iter_mut()
                .find(|line| line.seat == Some(seat));
            line.map(|line| line.seen = None).is_some()
        })
    }

    /// Leaves the spectators of the account `user` the table's side only, those who come later too: it holds a seat now.
    pub(crate) fn table_only(&self, user: UserId) {
        let mut shared = self.shared();
        if !shared.lines.table_only.contains(&user) {
            shared.lines.table_only.push(user);
        }
        for line in &mut shared.lines.watchers {
            if line.who.user == Some(user) {
                line.who.table_only = true;
                line.seen = None;
            }
        }
    }

    /// Whether the account with this number in the chat sees or has seen the game from a player's side, so what it writes
    /// may give a hand away: also after it moved, left or the player hid the hand. It says nothing about who hides.
    pub(crate) fn watcher_sees_hands(&self, number: u32) -> bool {
        self.shared().lines.sat.contains(&number)
    }

    /// Queues `message` for the spectator `id`.
    pub(crate) fn tell_watcher(&mut self, id: WatchId, message: &ServerMessage) {
        self.with(|lines| lines.send_to(message, |line| line.id == id));
    }

    /// Queues `message` for every page of the account with this number in the chat.
    pub(crate) fn send_watcher(&mut self, number: u32, message: &ServerMessage) {
        self.with(|lines| lines.send_to(message, |line| line.number == Some(number)));
    }

    /// The viewers whose spectators follow the game batch by batch, each once. A spectator whose side or whose view of a
    /// hand has changed since it was last shown the game follows again once it is ([`Seats::take_unshown`]).
    pub(crate) fn followed(&mut self) -> Vec<Viewer> {
        let mut shared = self.shared();
        if shared.turn != self.turn {
            return Vec::new();
        }
        shared.lines.sweep();
        let now: Vec<Viewer> = shared
            .lines
            .watchers
            .iter()
            .map(|line| shared.viewer(line))
            .collect();
        let mut viewers = Vec::new();
        for (line, viewer) in shared.lines.watchers.iter_mut().zip(now) {
            if line.seen != Some(viewer) {
                line.seen = None;
            } else if !viewers.contains(&viewer) {
                viewers.push(viewer);
            }
        }
        viewers
    }

    /// Queues `message`, made for `viewer`, for the spectators who may still see it; one whose side or whose view of a
    /// hand has changed since is left out and shown the game anew.
    pub(crate) fn send_followers(&mut self, viewer: Viewer, message: &ServerMessage) {
        let mut shared = self.shared();
        if shared.turn != self.turn {
            return;
        }
        let now: Vec<Viewer> = shared
            .lines
            .watchers
            .iter()
            .map(|line| shared.viewer(line))
            .collect();
        let mut now = now.into_iter();
        shared.lines.watchers.retain_mut(|line| {
            let still = now.next() == Some(viewer);
            if line.seen != Some(viewer) {
                return true;
            }
            if !still {
                line.seen = None;
                return true;
            }
            line.sink.try_send(message.clone()).is_ok()
        });
    }

    /// Has every spectator shown the game anew: its log was cut or replaced.
    pub(crate) fn show_all_again(&mut self) {
        self.with(|lines| {
            for line in &mut lines.watchers {
                line.seen = None;
            }
        });
    }

    /// The spectators waiting to be shown the game, by what they may see now.
    pub(crate) fn take_unshown(&mut self) -> Vec<(Viewer, Vec<WatchId>)> {
        let shared = self.shared();
        if shared.turn != self.turn {
            return Vec::new();
        }
        let mut waiting: Vec<(Viewer, Vec<WatchId>)> = Vec::new();
        for line in &shared.lines.watchers {
            let viewer = shared.viewer(line);
            if line.seen == Some(viewer) {
                continue;
            }
            match waiting.iter_mut().find(|(other, _)| *other == viewer) {
                Some((_, ids)) => ids.push(line.id),
                None => waiting.push((viewer, vec![line.id])),
            }
        }
        waiting
    }

    /// Queues `messages`, the game as `viewer` sees it, for the spectators `ids`; one who may see something else by now
    /// goes on waiting.
    pub(crate) fn show(&mut self, viewer: Viewer, ids: &[WatchId], messages: &[ServerMessage]) {
        let mut shared = self.shared();
        if shared.turn != self.turn {
            return;
        }
        let now: Vec<Viewer> = shared
            .lines
            .watchers
            .iter()
            .map(|line| shared.viewer(line))
            .collect();
        let mut now = now.into_iter();
        let Lines { watchers, sat, .. } = &mut shared.lines;
        watchers.retain_mut(|line| {
            // Asked for every spectator, so the list keeps step.
            let still = now.next() == Some(viewer);
            if !still || !ids.contains(&line.id) {
                return true;
            }
            line.seen = Some(viewer);
            if viewer.on_a_side() {
                sat.extend(line.number);
            }
            let place = ServerMessage::Watching {
                side: viewer.on_a_side().then(|| viewer.side()),
                table_only: line.who.table_only,
            };
            std::iter::once(&place)
                .chain(messages)
                .all(|message| line.sink.try_send(message.clone()).is_ok())
        });
    }

    /// Who watches, and from where, in the order they came; queues whose client went away are closed first.
    pub(crate) fn watchers(&mut self) -> Vec<WatcherView> {
        self.with(Lines::watchers)
    }

    /// Who watches when that changed since the seats were last told, and notes it as told.
    pub(crate) fn spectator_news(&mut self) -> Option<Vec<WatcherView>> {
        self.with(Lines::spectator_news)
    }

    /// Opens a queue for `seat`, replacing (and so closing) any earlier one; `None` for a seat that does not exist.
    pub(crate) fn attach(&mut self, seat: PlayerId) -> Option<Receiver<ServerMessage>> {
        self.with(|lines| lines.attach(seat))
    }

    /// Closes the queue of `seat`; its client sees the stream end.
    pub(crate) fn detach(&mut self, seat: PlayerId) {
        self.with(|lines| lines.detach(seat));
    }

    /// Seats with an open queue, in seat order; queues whose client went away are closed first.
    pub(crate) fn connected(&mut self) -> Vec<PlayerId> {
        self.with(Lines::connected)
    }

    /// Whether a client has been dropped since the last call (it hung up or could not keep up; not a `detach`), and
    /// forgets it. The table that was told of the seats at that moment is told again.
    pub(crate) fn take_gone(&mut self) -> bool {
        self.with(Lines::take_gone)
    }

    /// Resolves once some seat's or spectator's client has gone away without leaving (its queue is closed), at once
    /// if one already has; never while every client listens. A seat's client stays gone until [`Seats::take_gone`],
    /// whoever swept its queue before, and a spectator's queue stays until [`Seats::spectator_news`] sweeps it.
    pub(crate) async fn client_gone(&self) {
        let (untold, sinks) = self.with(|lines| (lines.gone, lines.sinks()));
        if untold {
            return;
        }
        let mut closed: Vec<Pin<Box<dyn Future<Output = ()> + Send + '_>>> = sinks
            .iter()
            .map(|sink| Box::pin(sink.closed()) as Pin<Box<dyn Future<Output = ()> + Send + '_>>)
            .collect();
        poll_fn(|cx| {
            if closed
                .iter_mut()
                .any(|wait| wait.as_mut().poll(cx).is_ready())
            {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }

    /// Queues `message` for `seat`, or for every spectator when `seat` is [`Seats::spectator`], without waiting; a
    /// full or abandoned queue drops that client.
    pub(crate) fn send(&mut self, seat: PlayerId, message: ServerMessage) {
        self.with(|lines| lines.send(seat, message));
    }

    /// Queues a copy of `message` for every connected seat and every spectator.
    pub(crate) fn broadcast(&self, message: &ServerMessage) {
        self.with(|lines| lines.broadcast(message));
    }
}

/// The live connection of each seat, if it has one, and of each spectator.
#[derive(Debug)]
struct Lines {
    sinks: Vec<Option<Sender<ServerMessage>>>,
    /// The spectators; one that hangs up or falls behind is dropped without a word to the table.
    watchers: Vec<Line>,
    /// The numbers of the accounts that have sat on a player's side, also of those that left.
    sat: BTreeSet<u32>,
    /// How many spectators ever came, which names the next one.
    came: u64,
    /// The spectators the seats were last told of.
    told_watchers: Vec<WatcherView>,
    /// The accounts that took a seat since the game was opened here: they watch from the table's side only.
    table_only: Vec<UserId>,
    capacity: usize,
    /// Set when a queue was dropped because its client hung up or fell behind; see [`Lines::take_gone`].
    gone: bool,
}

/// One spectator's connection.
#[derive(Debug)]
struct Line {
    id: WatchId,
    /// Its account's number in the chat; none for one without an account, who has no voice.
    number: Option<u32>,
    who: Watcher,
    /// The side it asked for; an account that sees the table's side only stays there.
    side: Option<PlayerId>,
    /// What it was last shown the game as, and has followed since; none while it waits to be shown it.
    seen: Option<Viewer>,
    /// The seat whose client it is, for a player who is out and watches: it shares that seat's queue, which brings it
    /// everything the whole table hears.
    seat: Option<PlayerId>,
    sink: Sender<ServerMessage>,
}

impl Lines {
    /// `seats` empty slots whose queues hold `capacity` messages (at least [`MIN_QUEUE`]).
    fn new(seats: usize, capacity: usize) -> Lines {
        Lines {
            sinks: (0..seats).map(|_| None).collect(),
            watchers: Vec::new(),
            sat: BTreeSet::new(),
            came: 0,
            told_watchers: Vec::new(),
            table_only: Vec::new(),
            capacity: capacity.max(MIN_QUEUE),
            gone: false,
        }
    }

    /// The viewer every spectator is: the number of seats, which names no seat.
    fn spectator(&self) -> PlayerId {
        PlayerId::from_index(self.sinks.len())
    }

    /// Opens a queue for one more spectator holding its `welcome`.
    fn watch(
        &mut self,
        mut who: Watcher,
        number: Option<u32>,
        side: Option<PlayerId>,
        welcome: ServerMessage,
    ) -> (WatchId, Receiver<ServerMessage>) {
        // Its socket may have been let in before the account took its seat.
        who.table_only |= who.user.is_some_and(|user| self.table_only.contains(&user));
        let (sink, inbox) = mpsc::channel(self.capacity);
        self.came += 1;
        let id = WatchId(self.came);
        if sink.try_send(welcome).is_ok() {
            let seats = self.sinks.len();
            // One account goes by one name, whenever its pages were opened.
            for line in &mut self.watchers {
                if number.is_some() && line.number == number {
                    line.who.name.clone_from(&who.name);
                }
            }
            // Whoever comes is told who is here, also in the place of one who left just now.
            self.told_watchers.clear();
            self.watchers.push(Line {
                id,
                number,
                who,
                side: side.filter(|side| side.index() < seats),
                seen: None,
                seat: None,
                sink,
            });
        }
        (id, inbox)
    }

    /// Has the client of `seat` watch from `side` over its own queue; nothing for a seat without a client.
    fn look_from(&mut self, seat: PlayerId, name: &str, side: Option<PlayerId>) {
        let side = side.filter(|side| side.index() < self.sinks.len());
        if let Some(line) = self
            .watchers
            .iter_mut()
            .find(|line| line.seat == Some(seat))
        {
            line.side = side;
            return;
        }
        let Some(Some(sink)) = self.sinks.get(seat.index()) else {
            return;
        };
        self.came += 1;
        self.watchers.push(Line {
            id: WatchId(self.came),
            number: None,
            who: Watcher {
                name: name.to_owned(),
                user: None,
                table_only: false,
            },
            side,
            seen: None,
            seat: Some(seat),
            sink: sink.clone(),
        });
    }

    /// Drops the spectators whose client went away.
    fn sweep(&mut self) {
        self.watchers.retain(|line| !line.sink.is_closed());
    }

    /// Queues `message` for the spectators `whom` picks; a full or abandoned queue drops that one.
    fn send_to(&mut self, message: &ServerMessage, whom: impl Fn(&Line) -> bool) {
        self.watchers
            .retain(|line| !whom(line) || line.sink.try_send(message.clone()).is_ok());
    }

    /// Who watches, and from where; queues whose client went away are closed first.
    fn watchers(&mut self) -> Vec<WatcherView> {
        self.sweep();
        self.watchers
            .iter()
            // A player who is out is at the table anyway: only the hand they look at is news.
            .filter(|line| line.seat.is_none() || line.side.is_some())
            .map(|line| WatcherView {
                name: line.who.name.clone(),
                number: line.number,
                sees_hands: line.seat.is_some()
                    || line.number.is_some_and(|number| self.sat.contains(&number)),
                side: line.side.filter(|_| !line.who.table_only),
                table_only: line.who.table_only,
            })
            .collect()
    }

    /// Who watches when that changed since the seats were last told, and notes it as told.
    fn spectator_news(&mut self) -> Option<Vec<WatcherView>> {
        let now = self.watchers();
        (now != self.told_watchers).then(|| {
            self.told_watchers.clone_from(&now);
            now
        })
    }

    /// Opens a queue for `seat`, replacing (and so closing) any earlier one; `None` for a seat that does not exist.
    fn attach(&mut self, seat: PlayerId) -> Option<Receiver<ServerMessage>> {
        let slot = self.sinks.get_mut(seat.index())?;
        let (sink, inbox) = mpsc::channel(self.capacity);
        *slot = Some(sink);
        self.watchers.retain(|line| line.seat != Some(seat));
        Some(inbox)
    }

    /// Closes the queue of `seat`; its client sees the stream end.
    fn detach(&mut self, seat: PlayerId) {
        if let Some(slot) = self.sinks.get_mut(seat.index()) {
            *slot = None;
        }
        self.watchers.retain(|line| line.seat != Some(seat));
    }

    /// Seats with an open queue, in seat order; queues whose client went away are closed first.
    fn connected(&mut self) -> Vec<PlayerId> {
        for slot in &mut self.sinks {
            if slot.as_ref().is_some_and(Sender::is_closed) {
                *slot = None;
                self.gone = true;
            }
        }
        self.sinks
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.is_some())
            .map(|(seat, _)| PlayerId::from_index(seat))
            .collect()
    }

    /// Whether a client has been dropped since the last call (it hung up or could not keep up; not a `detach`), and
    /// forgets it. The table that was told of the seats at that moment is told again.
    fn take_gone(&mut self) -> bool {
        std::mem::take(&mut self.gone)
    }

    /// The open queues, the spectators' last.
    fn sinks(&self) -> Vec<Sender<ServerMessage>> {
        self.sinks
            .iter()
            .flatten()
            .chain(self.watchers.iter().map(|line| &line.sink))
            .cloned()
            .collect()
    }

    /// Queues `message` for `seat`, or for every spectator when `seat` is [`Lines::spectator`], without waiting; a
    /// full or abandoned queue drops that client. A player who is out and watches hears it as their seat.
    fn send(&mut self, seat: PlayerId, message: ServerMessage) {
        if seat == self.spectator() {
            self.watchers
                .retain(|line| line.seat.is_some() || line.sink.try_send(message.clone()).is_ok());
            return;
        }
        let Some(slot) = self.sinks.get_mut(seat.index()) else {
            return;
        };
        let Some(sink) = slot else {
            return;
        };
        match sink.try_send(message) {
            Ok(()) => {}
            // The client must reconnect and resync; the game never waits for it.
            Err(TrySendError::Full(_) | TrySendError::Closed(_)) => {
                *slot = None;
                self.gone = true;
            }
        }
    }

    /// Queues a copy of `message` for every connected seat and every spectator.
    fn broadcast(&mut self, message: &ServerMessage) {
        for seat in 0..=self.sinks.len() {
            self.send(PlayerId::from_index(seat), message.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a seat's queue is bounded and never blocks the sender; overflow or abandonment drops only that client, and a new join replaces the old queue; spectators share every message sent to the spectator viewer, each starts with its own first messages, and none counts as a seat or a client gone; seats taken over by a new holder keep their clients, whom the old holder's copies no longer reach, and closed seats reach nobody; a side is followed once however many sit there and only by those who were shown the game from it, a hand hidden or a side left stops what was made before, an account that takes a seat is left the table's side, and the players hear who watches from where and never who hides.
    use super::*;

    fn line(n: u64) -> ServerMessage {
        ServerMessage::Spectators {
            count: u32::try_from(n).unwrap(),
            watchers: Vec::new(),
        }
    }

    /// A spectator on the table's side, welcomed with `welcome`.
    fn anybody(seats: &mut Seats, welcome: ServerMessage) -> Receiver<ServerMessage> {
        seats.watch(Watcher::default(), None, None, welcome).1
    }

    /// The spectator called `name` on `side`, its welcome read.
    fn named(
        seats: &mut Seats,
        name: &str,
        side: Option<PlayerId>,
    ) -> (WatchId, Receiver<ServerMessage>) {
        let who = Watcher {
            name: name.to_owned(),
            user: None,
            table_only: false,
        };
        let (id, mut inbox) = seats.watch(who, None, side, line(0));
        assert_eq!(inbox.try_recv().unwrap(), line(0));
        (id, inbox)
    }

    /// Shows the game to everybody who waits for it, as `line(n)`; how many views that took.
    fn show_all(seats: &mut Seats, n: u64) -> usize {
        let waiting = seats.take_unshown();
        for (viewer, ids) in &waiting {
            seats.show(*viewer, ids, &[line(n)]);
        }
        waiting.len()
    }

    /// Reads where the spectator is told it sits.
    fn place(inbox: &mut Receiver<ServerMessage>) -> (Option<PlayerId>, bool) {
        match inbox.try_recv().unwrap() {
            ServerMessage::Watching { side, table_only } => (side, table_only),
            other => panic!("expected a place, got {other:?}"),
        }
    }

    #[test]
    fn each_side_is_followed_once_however_many_sit_there_and_only_once_it_was_shown() {
        let mut seats = Seats::new(4, 32);
        let one = PlayerId(1);
        let mut watchers: Vec<_> = [Some(one), Some(one), None, Some(PlayerId(3))]
            .into_iter()
            .map(|side| named(&mut seats, "Eve", side).1)
            .collect();
        assert_eq!(seats.followed(), [], "nobody has seen the game yet");
        assert_eq!(show_all(&mut seats, 1), 3);
        assert_eq!(show_all(&mut seats, 1), 0, "and it is shown once");
        let viewers = seats.followed();
        assert_eq!(viewers.len(), 3);
        for (n, viewer) in viewers.iter().enumerate() {
            seats.send_followers(*viewer, &line(10 + n as u64));
        }
        for (inbox, (side, batch)) in watchers.iter_mut().zip([
            (Some(one), 10),
            (Some(one), 10),
            (None, 11),
            (Some(PlayerId(3)), 12),
        ]) {
            assert_eq!(place(inbox), (side, false));
            assert_eq!(inbox.try_recv().unwrap(), line(1));
            assert_eq!(inbox.try_recv().unwrap(), line(batch));
            assert!(inbox.try_recv().is_err());
        }
    }

    #[test]
    fn a_hand_hidden_or_a_side_left_between_projection_and_sending_stops_the_batch() {
        let (zero, one) = (PlayerId(0), PlayerId(1));
        for turned in [false, true] {
            let mut seats = Seats::new(2, 32);
            let (id, mut inbox) = named(&mut seats, "Eve", Some(zero));
            show_all(&mut seats, 1);
            assert_eq!(place(&mut inbox), (Some(zero), false));
            assert_eq!(inbox.try_recv().unwrap(), line(1));
            let [viewer] = seats.followed()[..] else {
                panic!("one side is watched");
            };
            // A copy of the seats does it, as the handle does while the game computes.
            if turned {
                seats.clone().turn_to(id, Some(one));
            } else {
                seats.clone().hide_hand(zero, true);
            }
            seats.send_followers(viewer, &line(2));
            seats.show(viewer, &[id], &[line(3)]);
            assert!(inbox.try_recv().is_err(), "neither the batch nor a view");
            assert_eq!(seats.followed(), [], "it follows again once shown");
            assert_eq!(show_all(&mut seats, 4), 1);
            let side = if turned { one } else { zero };
            assert_eq!(place(&mut inbox), (Some(side), false));
            assert_eq!(inbox.try_recv().unwrap(), line(4));
            assert_ne!(seats.followed(), [viewer]);
        }
    }

    #[test]
    fn an_account_that_takes_a_seat_loses_its_sides_on_every_connection() {
        let mut seats = Seats::new(2, 32);
        let user = UserId(uuid::Uuid::from_u128(7));
        let who = |name: &str, user| Watcher {
            name: name.to_owned(),
            user,
            table_only: false,
        };
        let mut queues: Vec<_> = [
            ("Ana", Some(user), Some(0)),
            ("Ana", Some(user), Some(0)),
            ("Eve", Some(UserId(uuid::Uuid::from_u128(8))), Some(1)),
            ("Guest", None, None),
        ]
        .into_iter()
        .map(|(name, user, number)| {
            let (id, inbox) = seats.watch(who(name, user), number, Some(PlayerId(1)), line(0));
            (id, number, inbox)
        })
        .collect();
        show_all(&mut seats, 1);
        seats.table_only(user);
        assert_eq!(show_all(&mut seats, 2), 1);
        for (at, (id, number, inbox)) in queues.iter_mut().enumerate() {
            assert_eq!(inbox.try_recv().unwrap(), line(0));
            assert_eq!(place(inbox), (Some(PlayerId(1)), false));
            assert_eq!(inbox.try_recv().unwrap(), line(1));
            assert!(
                number.is_none_or(|number| seats.watcher_sees_hands(number)),
                "what it saw it may still tell"
            );
            if at < 2 {
                assert_eq!(place(inbox), (None, true));
                assert_eq!(inbox.try_recv().unwrap(), line(2));
                seats.turn_to(*id, Some(PlayerId(0)));
            }
            assert!(inbox.try_recv().is_err());
        }
        assert_eq!(show_all(&mut seats, 3), 0, "it asks for a side in vain");
        // A socket let in before the account sat down joins after it.
        let (_, mut late) =
            seats.watch(who("Ana", Some(user)), Some(0), Some(PlayerId(1)), line(0));
        show_all(&mut seats, 4);
        assert_eq!(late.try_recv().unwrap(), line(0));
        assert_eq!(place(&mut late), (None, true));
        drop(late);
        let sides: Vec<_> = seats
            .watchers()
            .into_iter()
            .map(|watcher| (watcher.side, watcher.table_only))
            .collect();
        let beside = (Some(PlayerId(1)), false);
        assert_eq!(sides, [(None, true), (None, true), beside, beside]);
    }

    #[test]
    fn the_players_are_told_who_watches_from_where_and_never_who_hides() {
        let mut seats = Seats::new(3, 32);
        assert_eq!(seats.spectator_news(), None);
        let (id, _inbox) = named(&mut seats, "Eve", Some(PlayerId(1)));
        show_all(&mut seats, 1);
        assert_eq!(seats.spectator_news().unwrap()[0].side, Some(PlayerId(1)));
        seats.hide_hand(PlayerId(1), true);
        show_all(&mut seats, 2);
        assert_eq!(seats.spectator_news(), None, "a hide is no news");
        seats.turn_to(id, None);
        assert_eq!(seats.spectator_news().unwrap()[0].side, None);
    }

    #[test]
    fn messages_arrive_in_order() {
        let mut seats = Seats::new(2, 8);
        let mut inbox = seats.attach(PlayerId(1)).unwrap();
        for n in 0..5 {
            seats.send(PlayerId(1), line(n));
        }
        for n in 0..5 {
            assert_eq!(inbox.try_recv().unwrap(), line(n));
        }
    }

    #[test]
    fn a_holder_that_lost_the_seats_reaches_nobody() {
        let mut lost = Seats::new(2, 8);
        let mut inbox = lost.attach(PlayerId(0)).unwrap();
        let mut watcher = anybody(&mut lost, line(0));
        let mut second = lost.clone();
        let mut held = lost.take_over();
        lost.send(PlayerId(0), line(1));
        second.broadcast(&line(2));
        second.detach(PlayerId(0));
        assert!(
            lost.attach(PlayerId(0))
                .is_none_or(|mut mine| mine.try_recv().is_err())
        );
        held.broadcast(&line(3));
        assert_eq!(inbox.try_recv().unwrap(), line(3));
        assert_eq!(watcher.try_recv().unwrap(), line(0));
        assert_eq!(watcher.try_recv().unwrap(), line(3));
        assert_eq!(held.connected(), [PlayerId(0)]);

        // The end closes the queues whoever holds the seats.
        second.close();
        held.broadcast(&line(4));
        assert!(matches!(
            inbox.try_recv(),
            Err(tokio::sync::mpsc::error::TryRecvError::Disconnected)
        ));
    }

    #[test]
    fn a_full_queue_drops_that_client_only() {
        let mut seats = Seats::new(2, MIN_QUEUE);
        let mut slow = seats.attach(PlayerId(0)).unwrap();
        let mut fast = seats.attach(PlayerId(1)).unwrap();
        for n in 0..=(MIN_QUEUE as u64) {
            seats.broadcast(&line(n));
            assert!(fast.try_recv().is_ok());
        }
        assert_eq!(seats.connected(), [PlayerId(1)]);
        // The dropped client still drains what was queued, then sees the end of the stream.
        for n in 0..MIN_QUEUE as u64 {
            assert_eq!(slow.try_recv().unwrap(), line(n));
        }
        assert_eq!(
            slow.try_recv(),
            Err(mpsc::error::TryRecvError::Disconnected)
        );
    }

    #[test]
    fn an_abandoned_queue_is_forgotten() {
        let mut seats = Seats::new(2, 8);
        drop(seats.attach(PlayerId(0)).unwrap());
        assert_eq!(seats.connected(), Vec::<PlayerId>::new());
        seats.send(PlayerId(0), line(1));
        assert_eq!(seats.connected(), Vec::<PlayerId>::new());
    }

    #[test]
    fn attaching_again_closes_the_old_queue() {
        let mut seats = Seats::new(2, 8);
        let mut old = seats.attach(PlayerId(0)).unwrap();
        let mut new = seats.attach(PlayerId(0)).unwrap();
        seats.send(PlayerId(0), line(1));
        assert_eq!(new.try_recv().unwrap(), line(1));
        assert_eq!(old.try_recv(), Err(mpsc::error::TryRecvError::Disconnected));
    }

    #[test]
    fn unknown_seats_are_ignored() {
        let mut seats = Seats::new(2, 8);
        assert!(seats.attach(PlayerId(2)).is_none());
        seats.send(PlayerId(2), line(1));
        seats.detach(PlayerId(2));
        assert_eq!(seats.len(), 2);
    }

    #[test]
    fn the_queue_is_never_smaller_than_a_join() {
        let mut seats = Seats::new(1, 0);
        let mut inbox = seats.attach(PlayerId(0)).unwrap();
        for n in 0..MIN_QUEUE as u64 {
            seats.send(PlayerId(0), line(n));
        }
        assert_eq!(inbox.try_recv().unwrap(), line(0));
        assert_eq!(seats.connected(), [PlayerId(0)]);
    }

    #[test]
    fn a_dropped_client_is_remembered_once_however_it_was_found() {
        // Found by a sweep, by a send to a closed queue, and by a send to a full one.
        let mut seats = Seats::new(3, MIN_QUEUE);
        let (hung_up, too_slow, listening) = (
            seats.attach(PlayerId(0)).unwrap(),
            seats.attach(PlayerId(1)).unwrap(),
            seats.attach(PlayerId(2)).unwrap(),
        );
        assert!(!seats.take_gone(), "nobody has gone yet");
        drop(hung_up);
        assert_eq!(seats.connected(), [PlayerId(1), PlayerId(2)]);
        assert!(seats.take_gone());
        assert!(!seats.take_gone(), "and it is told once");

        let mut listening = listening;
        for n in 0..=MIN_QUEUE as u64 {
            seats.broadcast(&line(n));
            while listening.try_recv().is_ok() {}
        }
        assert!(
            seats.take_gone(),
            "a queue that overflowed is a client gone"
        );
        assert_eq!(seats.connected(), [PlayerId(2)]);
        drop(too_slow);
    }

    #[test]
    fn leaving_and_taking_a_seat_over_are_not_a_client_gone() {
        let mut seats = Seats::new(2, 8);
        let _kept = seats.attach(PlayerId(0)).unwrap();
        let _old = seats.attach(PlayerId(1)).unwrap();
        let _new = seats.attach(PlayerId(1)).unwrap();
        seats.detach(PlayerId(0));
        assert_eq!(seats.connected(), [PlayerId(1)]);
        assert!(!seats.take_gone());
    }

    #[tokio::test]
    async fn the_wait_for_a_client_gone_ends_when_a_queue_closes_and_not_before() {
        use std::time::Duration;
        use tokio::time::timeout;

        let mut seats = Seats::new(3, 8);
        // No seat connected, and seats whose clients listen: nothing to wait for.
        assert!(
            timeout(Duration::from_millis(30), seats.client_gone())
                .await
                .is_err()
        );
        let first = seats.attach(PlayerId(0)).unwrap();
        let second = seats.attach(PlayerId(2)).unwrap();
        assert!(
            timeout(Duration::from_millis(30), seats.client_gone())
                .await
                .is_err()
        );

        drop(second);
        timeout(Duration::from_secs(5), seats.client_gone())
            .await
            .expect("a closed queue ends the wait");
        // It stays ended until the caller takes the news, also once something else has swept the closed queue.
        timeout(Duration::from_secs(5), seats.client_gone())
            .await
            .expect("still closed");
        assert_eq!(seats.connected(), [PlayerId(0)]);
        timeout(Duration::from_secs(5), seats.client_gone())
            .await
            .expect("swept, and nobody was told");
        assert!(seats.take_gone());
        assert!(
            timeout(Duration::from_millis(30), seats.client_gone())
                .await
                .is_err()
        );
        drop(first);
    }

    #[test]
    fn spectators_share_what_the_spectator_viewer_is_sent_and_start_with_their_own() {
        let mut seats = Seats::new(2, 8);
        let mut seat = seats.attach(PlayerId(0)).unwrap();
        let mut first = anybody(&mut seats, line(10));
        let mut second = anybody(&mut seats, line(20));
        assert_eq!(seats.spectator(), PlayerId(2));
        assert_eq!(seats.watchers().len(), 2);
        seats.send(PlayerId(2), line(1));
        seats.broadcast(&line(2));
        for (inbox, own) in [(&mut first, 10), (&mut second, 20)] {
            assert_eq!(inbox.try_recv().unwrap(), line(own));
            assert_eq!(inbox.try_recv().unwrap(), line(1));
            assert_eq!(inbox.try_recv().unwrap(), line(2));
        }
        assert_eq!(
            seat.try_recv().unwrap(),
            line(2),
            "a seat gets the broadcast only"
        );
        assert!(seat.try_recv().is_err());
        assert_eq!(seats.connected(), [PlayerId(0)], "a spectator is no seat");
    }

    #[test]
    fn a_spectator_that_goes_or_falls_behind_is_dropped_without_a_client_gone() {
        let mut seats = Seats::new(1, MIN_QUEUE);
        let gone = anybody(&mut seats, line(0));
        let mut slow = anybody(&mut seats, line(0));
        slow.try_recv().unwrap();
        drop(gone);
        for n in 0..=(MIN_QUEUE as u64) {
            seats.send(PlayerId(1), line(n));
        }
        assert_eq!(seats.watchers(), []);
        assert!(!seats.take_gone());
        for n in 0..MIN_QUEUE as u64 {
            assert_eq!(slow.try_recv().unwrap(), line(n));
        }
        assert_eq!(
            slow.try_recv(),
            Err(mpsc::error::TryRecvError::Disconnected)
        );
    }

    #[test]
    fn a_spectator_whose_queue_cannot_take_a_view_is_closed_alone() {
        let mut seats = Seats::new(1, MIN_QUEUE);
        let (id, mut slow) = named(&mut seats, "Eve", None);
        let [(viewer, _)] = &seats.take_unshown()[..] else {
            panic!("one view is waited for");
        };
        let too_many: Vec<_> = (0..=MIN_QUEUE as u64).map(line).collect();
        seats.show(*viewer, &[id], &too_many);
        assert_eq!(seats.watchers(), []);
        assert!(!seats.take_gone());
        while slow.try_recv().is_ok() {}
        assert_eq!(
            slow.try_recv(),
            Err(mpsc::error::TryRecvError::Disconnected)
        );
    }
}
