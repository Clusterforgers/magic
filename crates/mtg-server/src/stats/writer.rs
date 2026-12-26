//! Counts each game when its end is written, and the games that ended before one by one: older ones, and all of them
//! after the definitions changed. A game only waits in this task, never the other way round.

use std::collections::VecDeque;
use std::time::Duration;

use tokio::sync::broadcast::error::RecvError;
use tokio::task::JoinHandle;

use super::{NotCounted, Stats};
use crate::game_id::GameId;
use crate::server::AppState;

/// The pause before the next older game while nobody plays.
const QUIET_PAUSE: Duration = Duration::from_millis(200);
/// The pause while somebody does.
const BUSY_PAUSE: Duration = Duration::from_secs(30);
/// The pause after the database could not be read or written.
const RETRY_PAUSE: Duration = Duration::from_mins(1);

/// What became of one game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// It is counted, or noted as one that cannot be.
    Settled,
    /// The database failed; the game is still to be counted.
    Later,
}

/// Starts the counting of a server with a database. It ends when the server stops.
pub(crate) fn spawn_writer(app: AppState) -> Option<JoinHandle<()>> {
    app.stats()?;
    // Heard from here on, so a game that ends while the older ones are listed is in one of the two.
    let ended = app.registry().ended_games();
    let mut stop = app.stop();
    Some(tokio::spawn(async move {
        tokio::select! {
            _ = stop.wait_for(|stopping| *stopping) => {}
            () = run(&app, ended) => {}
        }
    }))
}

async fn run(app: &AppState, mut ended: tokio::sync::broadcast::Receiver<GameId>) {
    let Some(stats) = app.stats() else {
        return;
    };
    let mut older: VecDeque<GameId> = VecDeque::new();
    // Set while the list of games to count is not known: at the start, after games were missed, after a failure.
    let mut unlisted = true;
    let mut again = Duration::ZERO;
    loop {
        let due = async {
            if unlisted {
                tokio::time::sleep(again).await;
            } else if older.is_empty() {
                std::future::pending::<()>().await;
            } else if app.registry().anybody_plays() {
                tokio::time::sleep(BUSY_PAUSE).await;
            } else {
                tokio::time::sleep(QUIET_PAUSE).await;
            }
        };
        let outcome = tokio::select! {
            game = ended.recv() => match game {
                Ok(game) => settle(app, stats, game).await,
                Err(RecvError::Lagged(_)) => {
                    unlisted = true;
                    again = Duration::ZERO;
                    continue;
                }
                Err(RecvError::Closed) => return,
            },
            () = due => {
                if unlisted {
                    match stats.store.uncounted().await {
                        Ok(games) => {
                            older = games.into();
                            unlisted = false;
                            Outcome::Settled
                        }
                        Err(error) => {
                            tracing::warn!(%error, "the games to count could not be listed");
                            Outcome::Later
                        }
                    }
                } else if let Some(game) = older.pop_front() {
                    settle(app, stats, game).await
                } else {
                    Outcome::Settled
                }
            }
        };
        if outcome == Outcome::Later {
            unlisted = true;
            again = RETRY_PAUSE;
        }
    }
}

/// Counts `game` and writes its facts, or why it has none.
async fn settle(app: &AppState, stats: &Stats, game: GameId) -> Outcome {
    let written = match app.registry().count_game(game).await {
        Ok(counted) => {
            if counted.facts.skipped > 0 {
                let skipped = counted.facts.skipped;
                tracing::warn!(%game, skipped, "events of a log were not understood");
            }
            stats.store.write(game, &counted).await
        }
        Err(NotCounted::Failed(detail)) => {
            tracing::warn!(%game, %detail, "a finished game cannot be counted");
            stats.store.write_failure(game, &detail).await
        }
        Err(NotCounted::PlayedOn) => return Outcome::Settled,
        Err(NotCounted::Later(detail)) => {
            tracing::warn!(%game, %detail, "a finished game waits to be counted");
            return Outcome::Later;
        }
    };
    match written {
        Ok(()) => Outcome::Settled,
        Err(error) => {
            tracing::warn!(%game, %error, "the facts of a game could not be written");
            Outcome::Later
        }
    }
}
