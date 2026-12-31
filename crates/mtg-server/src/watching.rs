//! Showing a running game to its spectators: each sees it from one side, and what a player keeps from them is never sent
//! (`docs/watching.md`).

use std::sync::Arc;

use mtg_core::ids::PlayerId;
use mtg_engine::GameState;
use mtg_engine::player::Player;
use mtg_protocol::{ErrorCode, PROTOCOL_VERSION, ServerMessage, Viewer, WatchSide};
use tokio::sync::mpsc::Receiver;

use crate::actor::{GameActor, Phase};
use crate::handle::JoinError;
use crate::presence;
use crate::running::Rejection;
use crate::seats::{WatchId, Watcher};
use crate::store::EventStore;
use crate::table::Reply;

/// Whether `seat` and everybody on its team is out of the game. No take-back brings them in again: the engine undoes
/// nothing that came before a loss.
fn is_out(state: &GameState, seat: PlayerId) -> bool {
    !state
        .players()
        .iter()
        .map(Player::id)
        .any(|player| state.is_alive(player) && state.are_teammates(player, seat))
}

/// A spectator's connection as the game answers it: its name and its queue.
pub(crate) type Watch = (WatchId, Receiver<ServerMessage>);

impl<S: EventStore> GameActor<S> {
    /// Connects a spectator to a running game: its welcome, its snapshot and the chat go to its own queue first. Without a wish it sits
    /// beside the first player who shows their hand.
    pub(crate) fn watch(
        &mut self,
        who: Watcher,
        side: Option<WatchSide>,
        reply: &Reply<Result<Watch, JoinError>>,
    ) {
        if !matches!(self.phase, Phase::Running(_)) {
            reply.send(Err(JoinError::NotStarted));
            return;
        }
        let side = match side {
            Some(side) => side.player(),
            None => (0..self.seats.len())
                .map(PlayerId::from_index)
                .find(|seat| !self.seats.hides_hand(*seat)),
        };
        let spectator = self.seats.spectator();
        let welcome = ServerMessage::Welcome {
            protocol_version: PROTOCOL_VERSION,
            game: self.id.to_string(),
            player: spectator,
            seats: u32::try_from(self.seats.len()).unwrap_or(u32::MAX),
            // The spectator viewer holds no seat, so every setting reads as its default.
            auto_pass: self.stops.auto_pass(spectator),
            yielding: self.yields.get(spectator),
            stops: self.stops.stops(spectator),
            full_control: self.stops.full_control(spectator),
            end_turn_by_hand: self.stops.end_turn_by_hand(spectator),
            auto_choices: self.stops.auto_choices(spectator),
            auto_yields: self.stops.auto_yields(spectator),
            auto_skips: self.stops.auto_skips(spectator),
        };
        let number = who
            .user
            .map(|user| Arc::make_mut(&mut self.room).number(user, &who.name));
        let watch = self.seats.watch(who, number, side, welcome);
        // Judged again as it is queued, so a player who hides meanwhile is not shown.
        self.show_watchers();
        let room = self.chat_room(number);
        self.seats.tell_watcher(watch.0, &room);
        reply.send(Ok(watch));
    }

    /// `seat` looks at the game from `side`, as a spectator does: only for a player who is out with their whole team,
    /// since whoever still plays may see no other hand.
    pub(crate) fn look_from(&mut self, seat: PlayerId, side: WatchSide) {
        let Phase::Running(running) = &self.phase else {
            self.refuse(seat, crate::actor::not_started());
            return;
        };
        if !is_out(running.engine.state(), seat) {
            let reason = "a player sits at their own seat";
            self.refuse(seat, Rejection::new(ErrorCode::BadMessage, reason));
            return;
        }
        let name = self.room.seat_name(seat).to_owned();
        // Shown once the task is done ([`GameActor::perform`]).
        self.seats.look_from(seat, &name, side.player());
    }

    /// Shows the game anew to every spectator whose side, or whose view of a hand, changed since it was last shown it, or
    /// whose log was cut: one snapshot for each side, however many sit there.
    pub(crate) fn show_watchers(&mut self) {
        for (viewer, ids) in self.seats.take_unshown() {
            let messages = self.shown_to(viewer);
            self.seats.show(viewer, &ids, &messages);
        }
    }

    /// The running game as `viewer` sees it: a snapshot, who decides and the result.
    fn shown_to(&mut self, viewer: Viewer) -> Vec<ServerMessage> {
        let connected = self.seats.connected();
        let Phase::Running(running) = &self.phase else {
            return Vec::new();
        };
        let mut messages = running.sync_after(viewer, true);
        for message in &mut messages {
            if let ServerMessage::Snapshot { state, .. } = message {
                presence::stamp(&mut state.table, &connected);
            }
        }
        messages.extend(self.cards_seen());
        messages
    }

    /// Tells `seat` whether its hand is hidden from spectators, which the handle has set already, and notes it for a
    /// restart. The spectators are shown the game anew once this task is done.
    pub(crate) async fn hand_hidden(&mut self, seat: PlayerId) {
        // Shown before the database is asked: nobody waits for it to stop seeing a hand.
        self.show_watchers();
        let on = self.seats.hides_hand(seat);
        self.seats.send(seat, ServerMessage::HandHidden { on });
        if let Some(recorder) = &self.recorder {
            recorder.hides_hand(seat, on).await;
        }
    }
}
