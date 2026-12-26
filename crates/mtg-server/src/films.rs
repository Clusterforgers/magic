//! Films: a finished game kept as the steps its seats saw, so that a replay needs neither the cards nor the rules of the
//! day it was played (`docs/replays.md`).
//!
//! [`shoot`] makes a film from a setup and a log, [`store`] keeps it, and [`Making`] is a film while it is being made:
//! whoever watches it already gets each page as it is ready. Which game is filmed when is the registry's
//! (`registry/replays.rs`).

mod moments;
mod reading;
mod shoot;
mod store;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use mtg_engine::GameSetup;
use sqlx::PgPool;
use tokio::sync::{Semaphore, SemaphorePermit, oneshot, watch};

use crate::cards::off_runtime;
use crate::game_id::GameId;
use crate::pg_store::PgEventStore;
use crate::replay::PAGE_STEPS;

use shoot::{Film, Packed, shoot};
pub(crate) use shoot::{Outline, Reel, Shown, unpack};
pub(crate) use store::FilmPages;
use store::FilmStore;

/// How many films somebody waits for are made at once: the games that just ended and the older ones asked for.
const LANES: usize = 1;

/// How far the making of a film is.
#[derive(Debug, Default)]
struct Progress {
    outline: Option<Outline>,
    /// The pages made so far, each for every viewer.
    pages: Vec<Vec<Packed>>,
    /// The film is stored, or will not be made: nothing more comes.
    over: bool,
}

/// A film while it is being made.
#[derive(Debug, Default)]
pub(crate) struct Making {
    progress: watch::Sender<Progress>,
    /// Whether somebody waits for it, so that it is not to pause for the games being played.
    awaited: AtomicBool,
}

/// What became of a page asked of a film being made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Awaited {
    /// The page, and how many steps the whole film has.
    Page(Packed, usize),
    /// The film has no such page.
    Missing,
    /// The film is made: the store has it, or a word of why there is none.
    Over,
}

impl Making {
    fn outlined(&self, outline: Outline) {
        self.progress
            .send_modify(|progress| progress.outline = Some(outline));
    }

    fn page_made(&self, page: &[Packed]) {
        self.progress
            .send_modify(|progress| progress.pages.push(page.to_vec()));
    }

    /// Notes that somebody waits for the film.
    pub(crate) fn await_it(&self) {
        self.awaited.store(true, Ordering::Relaxed);
    }

    /// Whether somebody waits for the film.
    pub(crate) fn awaited(&self) -> bool {
        self.awaited.load(Ordering::Relaxed)
    }

    /// The outline once it is known; none for a film that was not made.
    pub(crate) async fn outline(&self) -> Option<Outline> {
        let mut progress = self.progress.subscribe();
        let ready = progress
            .wait_for(|progress| progress.over || progress.outline.is_some())
            .await
            .ok()?;
        ready.outline.clone()
    }

    /// Returns once nothing more comes.
    pub(crate) async fn finished(&self) {
        // The sender lives as long as this does.
        let _ = self
            .progress
            .subscribe()
            .wait_for(|progress| progress.over)
            .await;
    }

    /// Page `page` for viewer `viewer` once it is made.
    pub(crate) async fn page(&self, viewer: usize, page: usize) -> Awaited {
        let past = |progress: &Progress| {
            progress
                .outline
                .as_ref()
                .is_some_and(|outline| page >= outline.steps.div_ceil(PAGE_STEPS))
        };
        let mut progress = self.progress.subscribe();
        let ready = progress
            .wait_for(|progress| progress.over || past(progress) || progress.pages.len() > page)
            .await;
        let Ok(ready) = ready else {
            return Awaited::Over;
        };
        if let (Some(made), Some(outline)) = (ready.pages.get(page), &ready.outline) {
            return made.get(viewer).map_or(Awaited::Missing, |packed| {
                Awaited::Page(Arc::clone(packed), outline.steps)
            });
        }
        if ready.over {
            Awaited::Over
        } else {
            Awaited::Missing
        }
    }
}

/// The films of a server with a database: the stored ones and those being made.
#[derive(Debug)]
pub(crate) struct Films {
    store: FilmStore,
    logs: PgEventStore,
    making: Mutex<HashMap<GameId, Arc<Making>>>,
    /// Taken by a film somebody waits for.
    lanes: Semaphore,
}

impl Films {
    /// The films kept in `pool`.
    pub(crate) fn new(pool: PgPool) -> Films {
        Films {
            store: FilmStore::new(pool.clone()),
            logs: PgEventStore::new(pool),
            making: Mutex::default(),
            lanes: Semaphore::new(LANES),
        }
    }

    /// The stored films.
    pub(crate) fn store(&self) -> &FilmStore {
        &self.store
    }

    /// The turn of a film somebody waits for, held until it is dropped.
    pub(crate) async fn lane(&self) -> Option<SemaphorePermit<'_>> {
        // The semaphore is never closed.
        self.lanes.acquire().await.ok()
    }

    /// Films `game`, which just ended under `setup`, behind its table's back.
    pub(crate) fn ended(self: &Arc<Self>, game: GameId, setup: GameSetup) {
        let Some(take) = self.begin(game) else {
            return;
        };
        let films = Arc::clone(self);
        tokio::spawn(async move {
            // A table that is loaded again after its end tells of it again.
            if matches!(films.store.get(game).await, Ok(Some(_))) {
                return;
            }
            let _lane = films.lane().await;
            let log = match films.logs.read_raw(game).await {
                Ok(log) => log,
                Err(error) => {
                    tracing::warn!(%game, %error, "a finished game waits to be filmed");
                    return;
                }
            };
            // A film without them is worth more than none.
            let shown = films.store.reactions(game).await.unwrap_or_else(|error| {
                tracing::warn!(%game, %error, "a film is made without its reactions");
                Vec::new()
            });
            // Decoding a long log is too much for the runtime's workers.
            match off_runtime(move || Reel::new(setup, log, true).with_reactions(shown)).await {
                Ok(reel) => take.make(reel, || {}).await,
                Err(error) => tracing::error!(%game, %error, "a log could not be decoded"),
            }
        });
    }

    fn all(&self) -> MutexGuard<'_, HashMap<GameId, Arc<Making>>> {
        self.making.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The film of `game` if it is being made.
    pub(crate) fn making(&self, game: GameId) -> Option<Arc<Making>> {
        self.all().get(&game).map(Arc::clone)
    }

    /// Enters the film of `game` as being made; none when it already is.
    pub(crate) fn begin(self: &Arc<Self>, game: GameId) -> Option<Take> {
        let making = Arc::new(Making::default());
        let mut all = self.all();
        if all.contains_key(&game) {
            return None;
        }
        all.insert(game, Arc::clone(&making));
        Some(Take {
            films: Arc::clone(self),
            game,
            making,
        })
    }
}

/// The making of one film; dropped, however it went, it tells whoever waits that nothing more comes.
#[derive(Debug)]
pub(crate) struct Take {
    films: Arc<Films>,
    game: GameId,
    making: Arc<Making>,
}

impl Take {
    /// The film being made.
    pub(crate) fn making(&self) -> &Arc<Making> {
        &self.making
    }

    /// Films `reel` on a thread of its own, never one of the games', and stores the film; `pause` is called now and then
    /// on that thread and may keep it waiting.
    pub(crate) async fn make(self, reel: Reel, pause: impl Fn() + Send + 'static) {
        let (send, made) = oneshot::channel();
        let making = Arc::clone(&self.making);
        let started = Instant::now();
        let filming = std::thread::Builder::new()
            .name("film".to_owned())
            .spawn(move || {
                // Nobody waits for it once the server stops.
                let _ = send.send(shoot(reel, &making, &pause));
            });
        if let Err(error) = filming {
            tracing::error!(game = %self.game, %error, "a game could not be filmed");
            return;
        }
        let Ok(film) = made.await else {
            tracing::error!(game = %self.game, "the filming of a game panicked");
            return;
        };
        let bytes: usize = film.pages.iter().flatten().map(|page| page.len()).sum();
        tracing::info!(
            game = %self.game,
            steps = film.steps,
            bytes,
            elapsed_ms = started.elapsed().as_millis(),
            "a game was filmed"
        );
        self.store(&film).await;
    }

    /// Stores that the game has no film, and why.
    pub(crate) async fn none(self, detail: String) {
        self.store(&Film::none(detail)).await;
    }

    async fn store(self, film: &Film) {
        if let Some(detail) = &film.detail {
            tracing::warn!(game = %self.game, steps = film.steps, %detail, "a game is not filmed whole");
        }
        if let Err(error) = self.films.store.write(self.game, film).await {
            tracing::warn!(game = %self.game, %error, "a film could not be stored");
        }
    }
}

impl Drop for Take {
    fn drop(&mut self) {
        // Out of the list first, so whoever hears that it is over finds the store and not this.
        self.films.all().remove(&self.game);
        self.making
            .progress
            .send_modify(|progress| progress.over = true);
    }
}
