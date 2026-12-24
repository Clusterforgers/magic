//! The join code and seat links of games in their lobby, kept for their hosts (`game_invites`).

use mtg_core::ids::PlayerId;
use sqlx::{Postgres, Transaction};

use super::{GameRecords, RecordError};
use crate::game_id::GameId;
use crate::join_code::JoinCode;
use crate::registry::Invites;
use crate::secret::SeatToken;

/// Stores the invites of a new game beside its record.
pub(super) async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    game: GameId,
    invites: &Invites,
) -> Result<(), RecordError> {
    let seats: Vec<i32> = invites
        .links
        .iter()
        .map(|(seat, _)| i32::try_from(seat.index()).unwrap_or(i32::MAX))
        .collect();
    let tokens: Vec<String> = invites
        .links
        .iter()
        .map(|(_, token)| token.expose().to_owned())
        .collect();
    sqlx::query!(
        "INSERT INTO game_invites (game_id, code, seats, tokens) VALUES ($1, $2, $3, $4)",
        game.uuid(),
        invites.code.expose(),
        &seats[..],
        &tokens[..],
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

impl GameRecords {
    /// The invites of a game in its lobby; none for a game stored before they were kept. A link that cannot be read is
    /// left out.
    pub(crate) async fn invites(&self, game: GameId) -> Result<Option<Invites>, RecordError> {
        let row = sqlx::query!(
            "SELECT code, seats, tokens FROM game_invites WHERE game_id = $1",
            game.uuid(),
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.and_then(|row| {
            let links = row.seats.iter().zip(&row.tokens);
            Some(Invites {
                code: JoinCode::parse(&row.code)?,
                links: links
                    .filter_map(|(seat, token)| {
                        let seat = PlayerId::from_index(usize::try_from(*seat).ok()?);
                        Some((seat, SeatToken::from_storage(token)?))
                    })
                    .collect(),
            })
        }))
    }
}
