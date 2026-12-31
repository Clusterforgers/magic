//! Questions asked ahead of their turn, on the actor's side ([`crate::running`], `ahead.rs`): what their seats alone are
//! told, and the plays made once a seat that answered ahead holds priority.

use mtg_core::ids::PlayerId;
use mtg_protocol::ServerMessage;

use crate::actor::{Fatal, GameActor, Phase};
use crate::running::{AheadNews, Issued, Withdrawn};
use crate::store::EventStore;

impl<S: EventStore> GameActor<S> {
    /// Asks the seats ahead anew under the stops and yields as they are now, after a seat changed its own.
    pub(crate) fn refresh_ahead(&mut self) {
        let Phase::Running(running) = &mut self.phase else {
            return;
        };
        let news = running.settle_ahead(true, &self.stops, &self.yields);
        self.tell_ahead(news, &[]);
    }

    /// Tells each seat what changed about the question it was asked ahead; one of the seats `asked` since hears only that
    /// a play it made was dropped, since its new question replaces the old one.
    pub(crate) fn tell_ahead(&mut self, news: AheadNews, asked: &[PlayerId]) {
        let AheadNews { issued, withdrawn } = news;
        for Withdrawn { seat, id, played } in withdrawn {
            let replaced =
                asked.contains(&seat) || issued.iter().any(|new| new.decision.player == seat);
            if played || !replaced {
                let message = ServerMessage::Withdrawn {
                    decision: id,
                    played,
                };
                self.seats.send(seat, message);
            }
        }
        // Nobody else hears of it, not even that a seat that is away was asked.
        for Issued {
            id,
            decision,
            deadline_ms,
            show_after_ms,
        } in issued
        {
            let seat = decision.player;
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
    }

    /// Whether a play given ahead can be made now.
    pub(crate) fn has_held(&self) -> bool {
        matches!(&self.phase, Phase::Running(running) if running.has_held())
    }

    /// Drops the play a seat gave ahead and returns the seat, whose question is open again.
    pub(crate) fn drop_held(&mut self) -> Option<PlayerId> {
        match &mut self.phase {
            Phase::Running(running) => running.take_held().map(|held| held.seat),
            Phase::Lobby { .. } => None,
        }
    }

    /// Makes the play a seat gave ahead, now that it holds priority.
    pub(crate) async fn play_held(&mut self) -> Result<(), Fatal> {
        let Phase::Running(running) = &mut self.phase else {
            return Ok(());
        };
        match running.take_held() {
            Some(held) => {
                self.answer_at(held.seat, held.id, held.answer, held.at)
                    .await
            }
            None => Ok(()),
        }
    }

    /// `seat` takes back the pass it gave ahead and is asked again; nothing when the pass has taken effect.
    pub(crate) fn take_back_pass(&mut self, seat: PlayerId) {
        let Phase::Running(running) = &mut self.phase else {
            return;
        };
        if let Some(issued) = running.release_pass(seat) {
            let news = AheadNews {
                issued: vec![issued],
                withdrawn: Vec::new(),
            };
            self.tell_ahead(news, &[]);
            // The seat looks at the window again, so nothing set since passes for it unseen.
            self.refresh_ahead();
        }
    }

    /// Tells each seat whether the table holds a pass of it, when that changed.
    pub(crate) fn tell_held_passes(&mut self) {
        let Phase::Running(running) = &mut self.phase else {
            return;
        };
        for (seat, held) in running.held_news() {
            self.seats.send(seat, ServerMessage::PassHeld { held });
        }
    }
}
