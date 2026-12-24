//! Reloading a running game from its stored log when a save finds that the log does not end where the game does: a
//! database crash lost its last events, or another server wrote to it ([server.md](../../../docs/server.md), Resume).

use std::pin::Pin;

use mtg_core::ids::PlayerId;
use mtg_engine::{Engine, Event, GameSetup};
use mtg_protocol::{ErrorCode, ServerMessage};

use crate::actor::{GameActor, Phase};
use crate::play::CommitError;
use crate::running::{Rejection, Running, count};
use crate::seat_deck::SeatDecks;
use crate::store::EventStore;

/// What the seat whose move found the log elsewhere is told.
const WENT_BACK: &str = "the game went back to its last saved moment, so the move was not used";

impl<S: EventStore> GameActor<S> {
    /// Plays on from the stored log after the save of `origin`'s move at `from_seq` found it holding `stored` events:
    /// the game is rebuilt from the log as a resume does, the move is refused as stale and every seat and spectator is
    /// shown the table as stored. A log that cannot be rebuilt leaves the game as it was and refuses the move as unsaved,
    /// so the next save tries again.
    ///
    /// Boxed here and not by the caller: every step is polled through `publish_with`, whose frame must not make room on
    /// the stack for a rebuild that almost never happens.
    pub(crate) fn reload(
        &mut self,
        origin: PlayerId,
        from_seq: u64,
        stored: u64,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.reload_now(origin, from_seq, stored))
    }

    /// [`GameActor::reload`] itself.
    async fn reload_now(&mut self, origin: PlayerId, from_seq: u64, stored: u64) {
        match self.rebuild().await {
            Ok(notices) => {
                tracing::warn!(game = %self.id, from_seq, stored, "the stored log does not end where the game does; the game goes on from the log");
                self.refuse(origin, Rejection::new(ErrorCode::StaleDecision, WENT_BACK));
                self.shown_again(notices).await;
            }
            Err(error) => {
                tracing::error!(game = %self.id, from_seq, stored, %error, "the stored log could not be reloaded");
                self.refuse(origin, error.into_rejection());
            }
        }
    }

    /// Goes on from `log`, the stored log, after a work that had written to the store was given up: a game that was
    /// still in its lobby starts from it, and every seat and spectator is shown the table as stored.
    pub(crate) async fn go_on_from(
        &mut self,
        mut log: Vec<Event>,
        held: usize,
    ) -> Result<(), CommitError> {
        let engine = match &mut self.phase {
            Phase::Lobby { .. } if log.is_empty() => return Ok(()),
            Phase::Lobby { .. } => {
                let manual_play = self.manual_play();
                let public = self
                    .decks
                    .as_deref()
                    .map_or_default(SeatDecks::public_seats);
                let engine = Engine::resume(GameSetup::clone(&self.setup), log)?;
                let running = Running::new(engine, self.pace)
                    .with_manual_play(manual_play)
                    .with_public_lists(public);
                self.phase = Phase::Running(Box::new(running));
                None
            }
            Phase::Running(running) => {
                // The events both logs hold, which is all the rebuild asks of the old one.
                log.truncate(held);
                Some(running.engine.without_log().with_log(log))
            }
        };
        if let (Phase::Running(running), Some(engine)) = (&mut self.phase, engine) {
            running.engine = engine;
        }
        let notices = self.rebuild().await?;
        self.shown_again(notices).await;
        Ok(())
    }

    /// Records the result, if the rebuilt game has one, and shows every client the table with `notices`.
    async fn shown_again(&mut self, notices: Vec<(PlayerId, ServerMessage)>) {
        let result = match &self.phase {
            Phase::Running(running) => running.engine.result(),
            Phase::Lobby { .. } => None,
        };
        // Before anyone hears `GameOver`, so a client that saw it can trust the record.
        if let (Some(recorder), Some(result)) = (&self.recorder, result) {
            recorder.finished(result).await;
        }
        self.announce_cut(notices);
    }

    /// Rebuilds the running game from the stored log, saves what the rebuild runs past (the engine's own steps to its
    /// next decision and the passes the windows give at once) and puts it in place of the game, settled as after a saved
    /// step; returns the notices of the yields and stops that changed. Nothing changes when a step fails.
    async fn rebuild(&mut self) -> Result<Vec<(PlayerId, ServerMessage)>, CommitError> {
        let Phase::Running(running) = &self.phase else {
            return Ok(Vec::new());
        };
        let log = self.store.load(self.id).await?;
        // Where the logs part: the passes the seats sent before that point are still theirs to go back to.
        let kept = running
            .engine
            .events()
            .iter()
            .zip(&log)
            .take_while(|(held, saved)| held == saved)
            .count();
        let from = log.len();
        let engine = Engine::resume(running.engine.setup().clone(), log)?;
        let mut reloaded = Box::new(running.reloaded(engine));
        let (mut yields, mut stops) = (self.yields.clone(), self.stops.clone());
        let mut events = reloaded.engine.events()[from..].to_vec();
        let halt = reloaded.skip_idle(&mut events, &mut stops, &mut yields)?;
        if !events.is_empty() {
            self.append(count(from), &events).await?;
        }
        self.asked.clear();
        self.go_backs.cut(count(kept));
        yields.drop_finished(reloaded.engine.state());
        yields.drop_reached(reloaded.engine.state());
        stops.drop_finished(reloaded.engine.state());
        let mut notices: Vec<(PlayerId, ServerMessage)> = self
            .yields
            .replace(yields)
            .into_iter()
            .map(|(seat, until)| (seat, ServerMessage::Yielding { until }))
            .collect();
        notices.extend(self.stops.replace(stops));
        reloaded.settle(false, halt);
        reloaded.settle_team(&self.stops, &self.yields);
        self.phase = Phase::Running(reloaded);
        Ok(notices)
    }
}
