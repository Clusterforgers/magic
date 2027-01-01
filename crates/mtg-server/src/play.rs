//! Playing: answers and concessions become persisted, projected batches for every connected seat.

use std::sync::Arc;

use mtg_core::ids::PlayerId;
use mtg_engine::manual::ManualAction;
use mtg_engine::{Answer, EngineError, Event, GameState};
use mtg_protocol::{
    CardsSeen, DecisionId, ErrorCode, EventBatch, ProtocolError, ServerMessage, Viewer,
    project_move,
};
use thiserror::Error;
use tokio::time::Instant;

use crate::actor::{Fatal, GameActor, Phase, not_started};
use crate::presence;
use crate::running::{Halt, Issued, Rejection, Step};
use crate::stops::{self, Stops};
use crate::store::{EventStore, StoreError};
use crate::yields::Yields;

/// Why a step could not be turned into something clients may see.
#[derive(Debug, Error)]
pub(crate) enum CommitError {
    /// The events could not be projected for a viewer.
    #[error("projection failed: {0}")]
    Projection(#[from] ProtocolError),
    /// The store refused the events.
    #[error("store failed: {0}")]
    Store(#[from] StoreError),
    /// The engine failed while passing for seats that had nothing to do.
    #[error("engine failed: {0}")]
    Engine(#[from] EngineError),
    /// The work was given up before it could save, and nobody waits for it any more.
    #[error("given up")]
    GivenUp,
}

impl CommitError {
    /// What the client is told; the details stay on the server.
    pub(crate) fn into_rejection(self) -> Rejection {
        let reason = match self {
            CommitError::Projection(_) | CommitError::Engine(_) | CommitError::GivenUp => {
                "the server failed to prepare the move; nothing happened"
            }
            CommitError::Store(_) => "the move could not be saved; nothing happened",
        };
        Rejection::new(ErrorCode::Internal, reason)
    }
}

impl<S: EventStore> GameActor<S> {
    /// Applies `seat`'s answer to the decision `id` if it is current, legal and can be saved; `same` when it stands for
    /// the equal triggers that wait too.
    pub(crate) async fn answer(
        &mut self,
        seat: PlayerId,
        id: DecisionId,
        answer: Answer,
        same: bool,
    ) -> Result<(), Fatal> {
        let Phase::Running(running) = &mut self.phase else {
            self.refuse(seat, not_started());
            return Ok(());
        };
        let taken = if same {
            running.answer_same(seat, id, answer)
        } else {
            running.answer(seat, id, answer)
        };
        match taken {
            Ok(step) => {
                if step.passed {
                    self.go_backs.sent(seat, step.from_seq);
                }
                self.publish(step).await
            }
            Err(rejection) => {
                self.refuse(seat, rejection);
                Ok(())
            }
        }
    }

    /// Removes `seat` from the game.
    pub(crate) async fn concede(&mut self, seat: PlayerId) -> Result<(), Fatal> {
        let Phase::Running(running) = &mut self.phase else {
            self.refuse(seat, not_started());
            return Ok(());
        };
        match running.concede(seat) {
            Ok(step) => self.publish(step).await,
            Err(rejection) => {
                self.refuse(seat, rejection);
                Ok(())
            }
        }
    }

    /// Applies `seat`'s manual action out of band, or keeps it until a replacement question is answered.
    pub(crate) async fn manual(
        &mut self,
        seat: PlayerId,
        action: ManualAction,
    ) -> Result<(), Fatal> {
        let Phase::Running(running) = &mut self.phase else {
            self.refuse(seat, not_started());
            return Ok(());
        };
        match running.manual(seat, action) {
            Ok(Some(step)) => self.publish(step).await,
            Ok(None) => Ok(()),
            Err(rejection) => {
                self.refuse(seat, rejection);
                Ok(())
            }
        }
    }

    /// Applies the oldest manual action that waited for a replacement question, once it is answered.
    pub(crate) async fn apply_deferred(&mut self) -> Result<(), Fatal> {
        let Phase::Running(running) = &mut self.phase else {
            return Ok(());
        };
        match running.take_deferred() {
            Some((seat, action)) => self.manual(seat, action).await,
            None => Ok(()),
        }
    }

    /// Persists a step and shows it to the table, or takes it back if it cannot be saved.
    ///
    /// First the seats the windows pass for at once ([`crate::windows`]: a seat that is not in Full Control and meets no
    /// window of its own, or that yields) are passed for, so the step, the passes that follow it and the save are
    /// one unit: either the whole stretch is kept or none of it. A seat that must wait at its window (`Window::dwells`)
    /// is not passed for here: the run stops at it and the pass comes as a step of its own when its dwell is over
    /// ([`GameActor::expire`]). The yields and the stops (with the modes) start from copies that replace the seats' own
    /// only once saved.
    pub(crate) async fn publish(&mut self, step: Step) -> Result<(), Fatal> {
        let yields = self.yields.clone();
        let stops = self.stops.clone();
        self.publish_with(step, yields, stops).await.map(drop)
    }

    /// [`publish`](GameActor::publish) with the yields and the stops the step starts from, which are kept only if
    /// it is saved; tells whether it was. A step that was not is undone, or gave way to the game as stored when the log
    /// does not end where the game does ([`GameActor::reload`]).
    pub(crate) async fn publish_with(
        &mut self,
        step: Step,
        mut yields: Yields,
        mut stops: Stops,
    ) -> Result<bool, Fatal> {
        let Step {
            before,
            checkpoint,
            attacker,
            mut events,
            from_seq,
            origin,
            keep_unchanged,
            passed,
            banks,
            times,
            cut,
        } = step;
        // The step's own events come first, so the passes that follow already meet the stops and the mode it left.
        stops.left(stops::place(&before), attacker.is_some(), &events);
        stops.resolved(&stops::by_hand_on_stack(&before), &events);
        if passed {
            stops.passed(origin);
        }
        if cut {
            self.go_backs.cut(from_seq);
        }
        let Phase::Running(running) = &mut self.phase else {
            return Ok(false);
        };
        let halt = running.skip_idle(&mut events, &mut stops, &mut yields);
        let earlier = std::mem::take(&mut self.asked);
        if halt == Halt::Ask {
            self.rehearse();
        }
        let committed = if cut {
            self.persist_cut(&events, from_seq).await
        } else {
            self.persist(&before, &events, from_seq).await
        };
        let Phase::Running(running) = &mut self.phase else {
            return Ok(false);
        };
        match committed {
            Ok(mut batches) => {
                for (_, batch) in &mut batches {
                    running.stamp(&mut batch.table);
                }
                yields.drop_finished(running.engine.state());
                yields.drop_reached(running.engine.state());
                stops.drop_finished(running.engine.state());
                let mut notices: Vec<(PlayerId, ServerMessage)> = self
                    .yields
                    .replace(yields)
                    .into_iter()
                    .map(|(seat, until)| (seat, ServerMessage::Yielding { until }))
                    .collect();
                notices.extend(self.stops.replace(stops));
                let mut next = running.settle(keep_unchanged, halt);
                next.extend(running.settle_team(&self.stops, &self.yields));
                let ahead = running.settle_ahead(keep_unchanged, &self.stops, &self.yields);
                for (seat, at) in running.passes_made() {
                    self.go_backs.sent(seat, at);
                }
                let asked: Vec<PlayerId> = next.iter().map(|new| new.decision.player).collect();
                if cut {
                    // The snapshot after a cut says the result itself.
                    self.record_result().await;
                }
                let started = Instant::now();
                if cut {
                    self.announce_cut(notices);
                } else {
                    self.announce(batches, notices, next);
                }
                self.tell_ahead(ahead, &asked);
                self.times.announce += started.elapsed();
                if !cut {
                    // The table sees the last move at once; the record waits for the disk.
                    self.record_result().await;
                    self.announce_result();
                }
                Ok(true)
            }
            Err(error) => {
                // Without the undo the game would run ahead of its record, so stop instead.
                running.engine.restore(checkpoint).map_err(|_| Fatal)?;
                running.restore_banks(banks, times);
                self.asked = earlier;
                if let CommitError::Store(StoreError::OutOfOrder { from_seq, stored }) = error {
                    self.reload(origin, from_seq, stored).await;
                } else {
                    self.refuse(origin, error.into_rejection());
                }
                Ok(false)
            }
        }
    }

    /// Projects `events` for the connected seats and once for each side somebody watches from, with who is
    /// connected, then saves them; nothing is sent yet.
    pub(crate) async fn persist(
        &mut self,
        before: &GameState,
        events: &[Event],
        from_seq: u64,
    ) -> Result<Vec<(Viewer, EventBatch)>, CommitError> {
        if events.is_empty() {
            return Ok(Vec::new()); // a cast in progress changes nothing worth saving or showing
        }
        let connected = self.seats.connected();
        let mut viewers: Vec<Viewer> = connected
            .iter()
            .copied()
            .filter(|seat| !self.seats.looks_around(*seat))
            .map(Viewer::from)
            .collect();
        viewers.extend(self.seats.followed());
        let started = Instant::now();
        let mut batches = if viewers.is_empty() {
            Vec::new()
        } else {
            let after = match &self.phase {
                Phase::Running(running) => Some(running.engine.state()),
                Phase::Lobby { .. } => None,
            };
            let batches = project_move(before, after, events, &viewers, from_seq, &mut self.views)?;
            debug_assert!(
                mtg_protocol::project_events(before, events, &viewers, from_seq)
                    .is_ok_and(|fresh| fresh == batches),
                "the kept views show another game than the state does"
            );
            batches
        };
        self.times.views += started.elapsed();
        self.times.viewers += viewers.len();
        self.times.events += events.len();
        let started = Instant::now();
        self.append(from_seq, events).await?;
        self.times.append += started.elapsed();
        let started = Instant::now();
        self.record_failed_reads(before, events).await;
        self.times.records += started.elapsed();
        for batch in &mut batches {
            presence::stamp(&mut batch.table, &connected);
        }
        self.presence.told(&connected);
        Ok(viewers.into_iter().zip(batches).collect())
    }

    /// Appends `events` to the stored log, unless the work was given up meanwhile.
    pub(crate) async fn append(&self, from_seq: u64, events: &[Event]) -> Result<(), CommitError> {
        if !self.ticket.save() {
            return Err(CommitError::GivenUp);
        }
        let appended = self.store.append(self.id, from_seq, events).await;
        self.ticket.saved();
        Ok(appended?)
    }

    /// Computes what asks the engine's decision, before the step that leads to it is saved: a card whose words never
    /// end must stop the step while it can still be undone.
    pub(crate) fn rehearse(&mut self) {
        let Phase::Running(running) = &self.phase else {
            return;
        };
        let started = Instant::now();
        if let Some(decision) = running.engine.offered_decision() {
            let asking = self.asking(&decision);
            self.asked = vec![(decision, asking)];
        }
        self.times.asking += started.elapsed();
    }

    /// Cuts the stored log back to `from_seq` and saves `events` after it; nothing is projected, since every viewer gets
    /// a snapshot ([`announce_cut`](GameActor::announce_cut)).
    async fn persist_cut(
        &mut self,
        events: &[Event],
        from_seq: u64,
    ) -> Result<Vec<(Viewer, EventBatch)>, CommitError> {
        let started = Instant::now();
        self.views.forget();
        if !self.ticket.save() {
            return Err(CommitError::GivenUp);
        }
        let cut = self.store.rewind(self.id, from_seq, events).await;
        self.ticket.saved();
        cut?;
        self.times.append += started.elapsed();
        self.times.events += events.len();
        Ok(Vec::new())
    }

    /// Tells every connected seat and spectator the game after a cut of the log: a snapshot marked `rewound`, who the
    /// game waits for, the seat's pending decision and the result, then each notice.
    pub(crate) fn announce_cut(&mut self, notices: Vec<(PlayerId, ServerMessage)>) {
        self.views.forget();
        let Phase::Running(running) = &mut self.phase else {
            return;
        };
        let _ = running.deciding_news();
        let connected = self.seats.connected();
        let Phase::Running(running) = &self.phase else {
            return;
        };
        let mut queued = Vec::new();
        for viewer in connected.iter().copied() {
            if self.seats.looks_around(viewer) {
                continue;
            }
            for mut message in running.sync_after(viewer, true) {
                if let ServerMessage::Snapshot { state, .. } = &mut message {
                    presence::stamp(&mut state.table, &connected);
                }
                queued.push((viewer, message));
            }
        }
        let seen = self.cards_seen();
        for (viewer, message) in queued {
            self.seats.send(viewer, message);
        }
        for viewer in connected.iter().copied() {
            if !self.seats.looks_around(viewer)
                && let Some(seen) = &seen
            {
                self.seats.send(viewer, seen.clone());
            }
        }
        self.seats.show_all_again();
        self.show_watchers();
        for (seat, notice) in notices {
            self.seats.send(seat, notice);
        }
        self.presence.told(&connected);
        self.take_back_news();
        self.go_back_news();
    }

    /// Records the server's `wrong` verdict for each ability the game left to the table in `events`, on the card whose
    /// rules it was (`before` still holds the source), so the card is played by hand from the next game.
    async fn record_failed_reads(&self, before: &GameState, events: &[Event]) {
        let Some(recorder) = &self.recorder else {
            return;
        };
        for event in events {
            let Event::AbilityLeftToTable(left) = event else {
                continue;
            };
            let card = before
                .object(left.source.id)
                .map(mtg_engine::object::GameObject::card);
            tracing::warn!(
                card = card.map_or("a card made during the step", |card| card.name.as_str()),
                text = left.text,
                "an ability was left to the table"
            );
            let identity = card.and_then(|card| card.identity.as_ref());
            if let Some(identity) = identity {
                recorder
                    .left_to_table(&identity.oracle_id, &left.text)
                    .await;
            }
        }
    }

    /// Records how the game ended, if it did, before anyone hears `GameOver`: a client that saw it can trust the record.
    pub(crate) async fn record_result(&mut self) {
        let started = Instant::now();
        if let (Some(recorder), Phase::Running(running)) = (&self.recorder, &self.phase)
            && let Some(result) = running.engine.result()
        {
            recorder.finished(result, running.engine.setup()).await;
        }
        self.times.records += started.elapsed();
    }

    /// Tells the table how the game ended, if it did.
    pub(crate) fn announce_result(&mut self) {
        let result = match &self.phase {
            Phase::Running(running) => running.engine.result(),
            Phase::Lobby { .. } => None,
        };
        if let Some(result) = result {
            self.seats.broadcast(&ServerMessage::GameOver { result });
        }
    }

    /// Sends saved events to their seats, then each notice of a change (yields, then stops and Full Control, then what each
    /// seat may take back), then
    /// each next decision to the seat it names; the result comes after them ([`announce_result`](GameActor::announce_result)).
    ///
    /// A yield that ended is told before the decision that ended it, so the prompt never appears under a
    /// "passing" notice; the stops are told in the same place.
    pub(crate) fn announce(
        &mut self,
        batches: Vec<(Viewer, EventBatch)>,
        notices: Vec<(PlayerId, ServerMessage)>,
        next: Vec<Issued>,
    ) {
        for (viewer, batch) in batches {
            let batch = ServerMessage::Events(batch);
            if viewer.on_a_side() || viewer.side() == self.seats.spectator() {
                self.seats.send_followers(viewer, &batch);
            } else {
                self.seats.send(viewer.side(), batch);
            }
        }
        for (seat, notice) in notices {
            self.seats.send(seat, notice);
        }
        self.take_back_news();
        self.go_back_news();
        for Issued {
            id,
            decision,
            deadline_ms,
            show_after_ms,
        } in next
        {
            let seat = decision.player;
            self.tell_away(seat, deadline_ms);
            let asking = self.rehearsed(&decision);
            self.seats.send(
                seat,
                ServerMessage::Decision {
                    id,
                    decision,
                    deadline_ms,
                    show_after_ms,
                    asking,
                },
            );
        }
        self.tell_waited_for();
        if let Phase::Running(running) = &mut self.phase
            && let Some(seats) = running.deciding_news()
        {
            self.seats.broadcast(&ServerMessage::Deciding { seats });
        }
        self.cards_seen_news();
    }

    /// The cards of the decks everybody has seen up to now; `None` when the log does not read, which marks nothing.
    fn seen_now(&mut self) -> Option<Arc<CardsSeen>> {
        let Phase::Running(running) = &self.phase else {
            return None;
        };
        let (setup, events) = (running.engine.setup(), running.engine.events());
        self.views
            .cards_seen(setup, events)
            .inspect_err(|error| tracing::warn!(%error, "could not read which cards were seen"))
            .ok()
    }

    /// Every card of the decks that everybody has seen, for a client that is shown the game anew.
    pub(crate) fn cards_seen(&mut self) -> Option<ServerMessage> {
        let cards = self.seen_now()?.since(None);
        (!cards.is_empty()).then_some(ServerMessage::CardsSeen { cards })
    }

    /// Tells the table which cards everybody has seen since it was last told.
    fn cards_seen_news(&mut self) {
        if self.seats.connected().is_empty() && self.seats.followed().is_empty() {
            return;
        }
        let Some(now) = self.seen_now() else {
            return;
        };
        let cards = now.since(self.cards_told.as_deref());
        self.cards_told = Some(now);
        if !cards.is_empty() {
            self.seats.broadcast(&ServerMessage::CardsSeen { cards });
        }
    }
}
