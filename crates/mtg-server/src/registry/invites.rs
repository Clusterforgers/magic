//! What the host of a lobby hands out to bring friends in: the join code and the links of the seats made with the game.
//!
//! They are kept in clear, for the host alone, until the lobby is over (`docs/server.md`, Open games).

use mtg_core::ids::PlayerId;

use super::Registry;
use super::claims::TableError;
use crate::game_id::GameId;
use crate::join_code::JoinCode;
use crate::records::SeatState;
use crate::secret::SeatToken;

/// The secrets of one game that its host may hand out; `Debug` prints none of them.
#[derive(Debug, Clone)]
pub struct Invites {
    /// The join code.
    pub code: JoinCode,
    /// The seats whose token was made with the game, but for the host's own and the bots'.
    pub links: Vec<(PlayerId, SeatToken)>,
}

/// A seat link the host may still hand out.
#[derive(Debug, Clone)]
pub struct InviteLink {
    /// The seat.
    pub seat: PlayerId,
    /// What the lobby calls it.
    pub name: String,
    /// The credential that opens it.
    pub token: SeatToken,
}

impl Registry {
    /// The join code and the seat links of a game in its lobby. Only the host (as `by`) may read them. A seat
    /// an account has taken is left out: its player comes back by signing in. The code is `None` where every seat has a
    /// link, so nobody can join by it, and for a game stored before invites were kept.
    pub async fn invites(
        &self,
        game: GameId,
        by: PlayerId,
    ) -> Result<(Option<JoinCode>, Vec<InviteLink>), TableError> {
        let handle = {
            let games = self.games();
            let entry = games.get(&game).ok_or(TableError::NotFound)?;
            if by != entry.host() {
                return Err(TableError::NotAllowed);
            }
            entry.handle.clone()
        };
        let status = handle.status().await;
        if status.map_err(|_| TableError::NotFound)?.started {
            return Err(TableError::Started);
        }
        let games = self.games();
        let entry = games.get(&game).ok_or(TableError::NotFound)?;
        let Some(invites) = &entry.invites else {
            return Ok((None, Vec::new()));
        };
        let links = invites.links.iter().filter_map(|(seat, token)| {
            let slot = entry.seats.get(seat.index())?;
            let free = slot.state == SeatState::Issued && slot.user.is_none();
            free.then(|| InviteLink {
                seat: *seat,
                name: slot.name.clone(),
                token: token.clone(),
            })
        });
        let by_code = entry
            .seats
            .iter()
            .any(|slot| slot.state != SeatState::Issued);
        Ok((by_code.then(|| invites.code.clone()), links.collect()))
    }
}
