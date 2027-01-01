//! A bot for a seat nobody takes: the host fills an open seat of the lobby, so a table does not wait for a friend who
//! stays away. The bot is removed like a player who joined, and its seat is open again.

use mtg_core::ids::PlayerId;

use super::claims::TableError;
use super::{Registry, SeatSlot};
use crate::bots::{BotLevel, BotSeat};
use crate::game_id::GameId;
use crate::random_deck::seed_for;
use crate::records::{Claimed, SeatState};
use crate::seat_deck::ChosenDeck;
use crate::secret::SeatToken;

impl Registry {
    /// Gives the open `seat` of a game in its lobby to a bot of `level` that plays `deck`, and tells the table. Only the
    /// host (as `by`) may. A table played on from a replay keeps the deck the seat has there; a Delves fight is refused.
    pub async fn fill_with_bot(
        &self,
        game: GameId,
        seat: PlayerId,
        by: PlayerId,
        level: BotLevel,
        deck: ChosenDeck,
    ) -> Result<(), TableError> {
        let table = self.table(game, |_| true).ok_or(TableError::NotFound)?;
        if by != table.host {
            return Err(TableError::NotAllowed);
        }
        if self.delve_of(game).is_some() {
            return Err(TableError::Fixed);
        }
        let _turn = table.turn.lock().await;
        let status = table.handle.status().await;
        if status.map_err(|_| TableError::NotFound)?.started {
            return Err(TableError::Started);
        }
        let name = {
            let games = self.games();
            let entry = games.get(&game).ok_or(TableError::NotFound)?;
            let slot = entry.seats.get(seat.index()).ok_or(TableError::NotFound)?;
            if slot.state != SeatState::Open {
                return Err(TableError::Taken);
            }
            free_bot_name(entry.seats.iter().map(|slot| slot.name.as_str()))
        };
        let deck = (!table.played_on).then(|| deck.for_table(table.format, &table.house_rules).0);
        // Nobody is told the token: it only makes the seat a held one like the others.
        let digest = SeatToken::generate()?.digest();
        if let Some(records) = &table.records {
            let claimed = records
                .claim_seat(game, seat, &name, digest.as_bytes(), None)
                .await?;
            if !matches!(claimed, Claimed::Done) {
                return Err(TableError::Taken);
            }
        }
        let bot = BotSeat { seat, level };
        let refusal = match table.handle.occupy_by_bot(bot, name.clone(), deck).await {
            Ok(true) => None,
            Ok(false) => Some(TableError::Started),
            Err(_) => Some(TableError::NotFound),
        };
        if let Some(refusal) = refusal {
            self.undo_claim(&table, game, seat).await;
            return Err(refusal);
        }
        {
            let mut games = self.games();
            let entry = games.get_mut(&game).ok_or(TableError::NotFound)?;
            if let Some(slot) = entry.seats.get_mut(seat.index()) {
                *slot = SeatSlot {
                    state: SeatState::Claimed,
                    name,
                    digest: Some(digest),
                    user: None,
                };
            }
            entry.bots.push(seat);
        }
        let seed = seed_for(&game.to_string(), seat.index());
        self.spawn_bots(game, &table.handle, &[bot], seed);
        tracing::info!(%game, seat = seat.get(), "seat filled with a bot");
        Ok(())
    }

    /// Stops the bot of `seat`, if one plays it, once the seat is open again.
    pub(super) fn bot_gone(&self, game: GameId, seat: PlayerId) {
        if let Some(entry) = self.games().get_mut(&game) {
            entry.bots.retain(|bot| *bot != seat);
            entry.bot_lives.retain(|life| life.seat != seat);
        }
    }
}

/// "Bot", or the first of "Bot 2", "Bot 3", … that no seat in `taken` goes by.
fn free_bot_name<'a>(taken: impl Iterator<Item = &'a str>) -> String {
    let taken: Vec<&str> = taken.collect();
    if !taken.iter().any(|name| *name == "Bot" || *name == "Bot 1") {
        return "Bot".to_owned();
    }
    let mut number = 2_usize;
    while taken.contains(&format!("Bot {number}").as_str()) {
        number += 1;
    }
    format!("Bot {number}")
}

#[cfg(test)]
mod tests {
    //! Goal: a bot that fills a seat goes by a name no other seat has, whatever bots and people sit there.
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::the_first(&["Ann", "", "Cy"], "Bot")]
    #[case::the_second(&["Ann", "Bot", ""], "Bot 2")]
    #[case::after_numbered_ones(&["Ann", "Bot 1", "Bot 2", ""], "Bot 3")]
    #[case::into_a_gap(&["Ann", "Bot", "", "Bot 3"], "Bot 2")]
    #[case::beside_a_person_called_bot(&["Bot", ""], "Bot 2")]
    fn the_name_is_free(#[case] taken: &[&str], #[case] expected: &str) {
        assert_eq!(free_bot_name(taken.iter().copied()), expected);
    }
}
