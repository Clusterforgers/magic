//! Team consults on the opening hands (CR 805.3a): a seat's advice on a teammate's keep, mulligan or bottomed cards
//! goes to the seats of that team only. Advice is never stored or logged and never answers the teammate's decision.

use mtg_core::ids::PlayerId;
use mtg_engine::tm1d_consult::OpeningAdvice;
use mtg_protocol::{ErrorCode, ServerMessage};

use crate::actor::{GameActor, Phase, not_started};
use crate::running::Rejection;
use crate::store::EventStore;

impl<S: EventStore> GameActor<S> {
    /// Tells `seat`'s advice to `to` to their team, or refuses it when the engine does not let `seat` consult on it.
    pub(crate) fn consult(&mut self, seat: PlayerId, to: PlayerId, advice: OpeningAdvice) {
        let team: Result<Vec<PlayerId>, Rejection> = match &self.phase {
            Phase::Running(running) => {
                let state = running.engine.state();
                state
                    .tm1d_check_advice(seat, to, &advice)
                    .map(|()| {
                        (0..self.seats.len())
                            .map(PlayerId::from_index)
                            .filter(|other| state.are_teammates(to, *other))
                            .collect()
                    })
                    .map_err(|error| Rejection::new(ErrorCode::IllegalAnswer, error.to_string()))
            }
            Phase::Lobby { .. } => Err(not_started()),
        };
        match team {
            Ok(team) => {
                let message = ServerMessage::Consulted {
                    from: seat,
                    to,
                    advice,
                };
                for other in team {
                    self.seats.send(other, message.clone());
                }
            }
            Err(rejection) => self.refuse(seat, rejection),
        }
    }
}
