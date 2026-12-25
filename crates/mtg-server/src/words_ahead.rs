//! The words of a game's cards, written as the game begins: the first question an ability asks finds its clause by writing
//! the ability again for each stand-in, which can take longer than a move may (`docs/performance.md`, Questions). One
//! thread words the decks of one game after the other; what it has worded every game finds kept
//! (`mtg_protocol::word_card`), and a move that comes first words what it needs itself.

use std::collections::HashSet;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use mtg_core::halt::{Halt, caught, until};
use mtg_engine::GameSetup;
use mtg_protocol::word_card;
use tokio::sync::Semaphore;

use crate::actor::GameActor;

/// The one thread that words ahead.
static THREAD: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(1)));

/// The time one card may take; what it worded by then is kept.
const A_CARD: Duration = Duration::from_secs(2);

impl<S> GameActor<S> {
    /// Has the cards of this game worded beside it, if the server words ahead.
    pub(crate) fn word_ahead(&self) {
        if self.words_ahead {
            tokio::spawn(word_decks(Arc::clone(&self.setup)));
        }
    }
}

/// Words every card the seats of `setup` play once.
async fn word_decks(setup: Arc<GameSetup>) {
    // The semaphore is never closed.
    let Ok(turn) = Arc::clone(&THREAD).acquire_owned().await else {
        return;
    };
    let worded = tokio::task::spawn_blocking(move || {
        let _turn = turn;
        let mut met = HashSet::new();
        let cards = setup
            .players
            .iter()
            .flat_map(|player| player.library.iter().chain(&player.commanders));
        for card in cards.filter(|card| met.insert(card.name.as_str())) {
            caught(|| until(Halt::at(Instant::now() + A_CARD), || word_card(card)));
        }
    });
    if let Err(error) = worded.await {
        tracing::warn!(%error, "wording a game's cards ahead failed");
    }
}

#[cfg(test)]
mod tests {
    //! Goal: once the decks of a game are worded, every card's abilities and the clauses of its questions are found kept
    //! on any thread, one deck after the other and a card in several decks once.
    #![allow(clippy::unwrap_used)]
    use mtg_protocol::wordings_worded;

    use super::*;

    #[tokio::test]
    async fn the_cards_of_both_games_are_found_worded() {
        let setups: Vec<_> = (0..2)
            .map(|seed| Arc::new(mtg_testkit::trigger_fuzz_setup(2, seed)))
            .collect();
        let games = setups
            .iter()
            .map(|setup| tokio::spawn(word_decks(Arc::clone(setup))));
        for game in games.collect::<Vec<_>>() {
            game.await.unwrap();
        }
        let start = wordings_worded();
        let cards = setups.iter().flat_map(|setup| &setup.players);
        for card in cards.flat_map(|player| &player.library) {
            word_card(card);
        }
        assert_eq!(wordings_worded() - start, 0);
    }
}
