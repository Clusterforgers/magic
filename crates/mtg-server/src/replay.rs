//! Replays: a finished game's log cut into steps and projected for one viewer, with what that viewer may know.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use mtg_core::ids::PlayerId;
use mtg_engine::{EngineError, Event, GameSetup, apply_event, replay};
use mtg_protocol::{EventBatch, ProtocolError, StepProjector};
use serde_json::value::RawValue;
use thiserror::Error;
use tokio::sync::watch;

use crate::game_id::GameId;

/// Why a log could not be replayed.
#[derive(Debug, Error)]
pub enum ReplayError {
    /// The log does not apply to the game's setup.
    #[error("the log does not replay: {0}")]
    Engine(#[from] EngineError),
    /// A step could not be projected.
    #[error("a step could not be projected: {0}")]
    Protocol(#[from] ProtocolError),
    /// The steps could not be written as JSON.
    #[error("the steps could not be written: {0}")]
    Json(#[from] serde_json::Error),
    /// A thread building pages panicked.
    #[error("a thread building the replay panicked")]
    Panicked,
}

/// Whether `event` is bookkeeping a person would not stop the replay for: priority, an empty mana pool, the start of a
/// turn or step. A step of the replay ends only once it holds an event that is not.
fn quiet(event: &Event) -> bool {
    matches!(
        event,
        Event::PriorityGranted { .. }
            | Event::PriorityPassed { .. }
            | Event::StepBegan { .. }
            | Event::StepDone { .. }
            | Event::TurnBegan { .. }
            | Event::NothingToDo { .. }
            | Event::ManaPoolEmptied { .. }
    )
}

/// The log cut into steps: a step ends where a player is given priority after something that is not bookkeeping
/// happened, so each step shows a change and the quiet passes between two changes join the next one.
pub fn cut(events: &[Event]) -> Vec<&[Event]> {
    let mut steps = Vec::new();
    let (mut start, mut loud) = (0, false);
    for (at, event) in events.iter().enumerate() {
        if loud && matches!(event, Event::PriorityGranted { .. }) {
            steps.push(&events[start..at]);
            (start, loud) = (at, false);
        }
        loud |= !quiet(event);
    }
    if start < events.len() {
        steps.push(&events[start..]);
    }
    steps
}

/// The steps of the game of `setup` whose log is `events`, as `viewer` sees them: the first at `from_seq` 0 starts the
/// view and each later one folds into it, exactly as the batches a client of that seat (or a spectator, for a viewer
/// past the last seat) was sent.
pub fn steps(
    setup: &GameSetup,
    events: &[Event],
    viewer: PlayerId,
) -> Result<Vec<EventBatch>, ReplayError> {
    let mut projector = StepProjector::new(replay(setup, &[])?, viewer, 0);
    cut(events)
        .into_iter()
        .map(|step| Ok(projector.step(step)?))
        .collect()
}

/// How many steps one page of a replay holds.
pub const PAGE_STEPS: usize = 50;

/// One page of a replay as the JSON array of its steps.
pub type Page = Arc<RawValue>;

/// The pages built so far, and whether the build failed.
#[derive(Debug, Default)]
struct Progress {
    pages: Vec<Option<Page>>,
    failed: bool,
}

/// The replay of one game seen from one seat, built page by page in the background: a page is ready once its steps
/// are, so the first can be sent long before the last is built. Several threads each build a run of pages, each from
/// the state the log folds to at its first step.
#[derive(Debug)]
pub struct ReplayBuild {
    total: usize,
    progress: watch::Sender<Progress>,
}

impl ReplayBuild {
    /// Starts building the steps of the game of `setup` whose log is `events` as `viewer` sees them, on `workers`
    /// threads of its own.
    pub fn start(
        setup: GameSetup,
        events: Vec<Event>,
        viewer: PlayerId,
        workers: usize,
    ) -> Arc<ReplayBuild> {
        let total = cut(&events).len();
        let pages = total.div_ceil(PAGE_STEPS);
        let build = Arc::new(ReplayBuild {
            total,
            progress: watch::Sender::new(Progress {
                pages: vec![None; pages],
                failed: false,
            }),
        });
        let building = Arc::clone(&build);
        std::thread::spawn(move || {
            if let Err(error) = building.run(&setup, &events, viewer, workers) {
                tracing::error!(%error, "a replay could not be built");
                building
                    .progress
                    .send_modify(|progress| progress.failed = true);
            }
        });
        build
    }

    /// Builds every page: the log is folded once, and at the first step of each worker's run of pages a copy of the
    /// state starts that worker.
    fn run(
        &self,
        setup: &GameSetup,
        events: &[Event],
        viewer: PlayerId,
        workers: usize,
    ) -> Result<(), ReplayError> {
        let steps = cut(events);
        let pages = steps.len().div_ceil(PAGE_STEPS);
        let workers = workers.clamp(1, pages.max(1));
        let mut state = replay(setup, &[])?;
        std::thread::scope(|scope| {
            let mut runs = Vec::new();
            let (mut at, mut from_seq) = (0, 0u64);
            for worker in 0..workers {
                let (first, last) = (pages * worker / workers, pages * (worker + 1) / workers);
                while at < first * PAGE_STEPS {
                    for event in steps[at] {
                        apply_event(&mut state, event)?;
                    }
                    from_seq += steps[at].len() as u64;
                    at += 1;
                }
                let projector = StepProjector::new(state.clone(), viewer, from_seq);
                let steps = &steps;
                runs.push(scope.spawn(move || self.build_pages(projector, steps, first..last)));
            }
            runs.into_iter()
                .try_for_each(|run| run.join().unwrap_or(Err(ReplayError::Panicked)))
        })
    }

    /// Builds pages `pages` with `projector` standing at the first step of the first of them; a failure fails the
    /// whole build at once, so nobody waits for the other runs.
    fn build_pages(
        &self,
        mut projector: StepProjector,
        steps: &[&[Event]],
        pages: std::ops::Range<usize>,
    ) -> Result<(), ReplayError> {
        for page in pages {
            if self.progress.borrow().failed {
                return Ok(());
            }
            let end = ((page + 1) * PAGE_STEPS).min(steps.len());
            let built = steps[page * PAGE_STEPS..end]
                .iter()
                .map(|step| projector.step(step))
                .collect::<Result<Vec<_>, _>>()
                .map_err(ReplayError::from)
                .and_then(|batches| Ok(serde_json::value::to_raw_value(&batches)?));
            match built {
                Ok(json) => self
                    .progress
                    .send_modify(|progress| progress.pages[page] = Some(Arc::from(json))),
                Err(error) => {
                    self.progress.send_modify(|progress| progress.failed = true);
                    return Err(error);
                }
            }
        }
        Ok(())
    }

    /// How many steps the replay has.
    pub fn total(&self) -> usize {
        self.total
    }

    /// How many pages the replay has.
    pub fn pages(&self) -> usize {
        self.total.div_ceil(PAGE_STEPS)
    }

    /// Whether every page is built.
    pub fn done(&self) -> bool {
        self.progress.borrow().pages.iter().all(Option::is_some)
    }

    /// The bytes of the pages built so far.
    pub fn bytes(&self) -> usize {
        self.progress
            .borrow()
            .pages
            .iter()
            .flatten()
            .map(|page| page.get().len())
            .sum()
    }

    /// Page `page` once it is built; `None` for a page past the last or a build that failed.
    pub async fn page(&self, page: usize) -> Option<Page> {
        if page >= self.pages() {
            return None;
        }
        let mut progress = self.progress.subscribe();
        let ready = progress
            .wait_for(|progress| progress.failed || progress.pages[page].is_some())
            .await
            .ok()?;
        ready.pages[page].clone()
    }
}

/// The replays built lately, one per game and seat, kept while their pages stay within a byte budget; the least lately
/// asked goes first. A finished game never changes, so an entry is never stale.
pub struct ReplayCache {
    entries: Mutex<VecDeque<(GameId, PlayerId, Arc<ReplayBuild>)>>,
    budget: usize,
}

impl ReplayCache {
    /// An empty cache holding at most `budget` bytes of pages (and always the newest entry).
    pub fn new(budget: usize) -> ReplayCache {
        ReplayCache {
            entries: Mutex::new(VecDeque::new()),
            budget,
        }
    }

    fn entries(&self) -> MutexGuard<'_, VecDeque<(GameId, PlayerId, Arc<ReplayBuild>)>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The build of `game` seen from `viewer`, if kept; it becomes the latest asked.
    pub fn get(&self, game: GameId, viewer: PlayerId) -> Option<Arc<ReplayBuild>> {
        let mut entries = self.entries();
        let at = entries
            .iter()
            .position(|(id, seat, _)| *id == game && *seat == viewer)?;
        let entry = entries.remove(at)?;
        let build = Arc::clone(&entry.2);
        entries.push_back(entry);
        Some(build)
    }

    /// The build of `game` seen from `viewer`: the one kept, else `start()`'s, kept from now on. Builds asked for
    /// least lately go while the kept pages exceed the budget.
    pub fn get_or_start(
        &self,
        game: GameId,
        viewer: PlayerId,
        start: impl FnOnce() -> Arc<ReplayBuild>,
    ) -> Arc<ReplayBuild> {
        if let Some(build) = self.get(game, viewer) {
            return build;
        }
        let build = start();
        let mut entries = self.entries();
        entries.push_back((game, viewer, Arc::clone(&build)));
        let mut total: usize = entries.iter().map(|(_, _, build)| build.bytes()).sum();
        while total > self.budget && entries.len() > 1 {
            if let Some((_, _, gone)) = entries.pop_front() {
                total -= gone.bytes();
            }
        }
        build
    }

    /// How many builds are kept.
    pub fn len(&self) -> usize {
        self.entries().len()
    }

    /// Whether no build is kept.
    pub fn is_empty(&self) -> bool {
        self.entries().is_empty()
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the steps of a replay are the whole log in order with no step of bookkeeping alone, and folded one after the other they end in exactly the view the viewer has of the final state, for every seat and a spectator of 2 to 4-seat bot games; a spectator's steps name no card of a hand.
    #![allow(clippy::unwrap_used)]
    use mtg_protocol::{StateView, spectator_viewer};
    use mtg_testkit::{fuzz_setup, play_game};
    use rstest::rstest;

    use super::*;

    fn game(seats: usize, seed: u64) -> (GameSetup, Vec<Event>) {
        let setup = fuzz_setup(seats, seed);
        let outcome = play_game(setup.clone(), seed).unwrap();
        (setup, outcome.events)
    }

    #[rstest]
    fn the_steps_fold_into_the_final_view(
        #[values(2, 3, 4)] seats: usize,
        #[values(1, 2)] seed: u64,
    ) {
        let (setup, events) = game(seats, seed);
        let last = replay(&setup, &events).unwrap();
        let cuts = cut(&events);
        assert_eq!(cuts.concat(), events);
        assert!(
            cuts.iter()
                .skip(1)
                .all(|step| step.iter().any(|event| !quiet(event)))
        );
        let viewers = (0..seats)
            .map(PlayerId::from_index)
            .chain([spectator_viewer(&last)]);
        for viewer in viewers {
            let batches = steps(&setup, &events, viewer).unwrap();
            assert_eq!(batches.len(), cuts.len());
            let mut view = StateView::from_first_batch(&batches[0]).unwrap();
            for batch in &batches[1..] {
                view.apply(batch);
            }
            assert_eq!(view, StateView::for_player(&last, viewer), "{viewer:?}");
        }
    }

    #[test]
    fn a_spectator_sees_no_hand() {
        let (setup, events) = game(3, 4);
        let spectator = spectator_viewer(&replay(&setup, &[]).unwrap());
        for batch in steps(&setup, &events, spectator).unwrap() {
            assert!(
                batch
                    .objects
                    .iter()
                    .all(|object| !matches!(object.zone, mtg_engine::zones::Zone::Hand(_)))
            );
        }
    }
}

#[cfg(test)]
mod build_tests {
    //! Goal: a replay built in pages on any number of threads is exactly the steps a projection of each step from the state before it gives, its first page of a long four-seat Commander game is ready long before its last, and the cache gives a seat's build again without building it twice, dropping the least lately asked past its budget.
    #![allow(clippy::unwrap_used)]
    use std::time::Instant;

    use mtg_engine::apply_event;
    use mtg_protocol::project_events;
    use mtg_testkit::{commander_fuzz_setup, fuzz_setup, play_game};
    use rstest::rstest;

    use super::*;

    /// The steps as `project_events` gives each from the state before it, folding the state a second time.
    fn reference(setup: &GameSetup, events: &[Event], viewer: PlayerId) -> Vec<EventBatch> {
        let mut state = replay(setup, &[]).unwrap();
        let mut from = 0u64;
        let mut batches = Vec::new();
        for step in cut(events) {
            batches.append(&mut project_events(&state, step, &[viewer], from).unwrap());
            for event in step {
                apply_event(&mut state, event).unwrap();
            }
            from += step.len() as u64;
        }
        batches
    }

    async fn all_pages(build: &ReplayBuild) -> Vec<EventBatch> {
        let mut steps = Vec::new();
        for page in 0..build.pages() {
            let json = build.page(page).await.unwrap();
            steps.extend(serde_json::from_str::<Vec<EventBatch>>(json.get()).unwrap());
        }
        steps
    }

    #[rstest]
    #[tokio::test]
    async fn the_pages_are_the_steps_whatever_the_threads(
        #[values(1, 3)] workers: usize,
        #[values(0, 2)] seat: usize,
    ) {
        let setup = fuzz_setup(4, 3);
        let events = play_game(setup.clone(), 3).unwrap().events;
        let viewer = PlayerId::from_index(seat);
        let want = reference(&setup, &events, viewer);
        assert_eq!(steps(&setup, &events, viewer).unwrap(), want);
        let build = ReplayBuild::start(setup, events, viewer, workers);
        assert_eq!(build.total(), want.len());
        assert!(build.pages() > 3);
        assert_eq!(all_pages(&build).await, want);
        assert!(build.done());
        assert!(build.page(build.pages()).await.is_none());
    }

    #[tokio::test]
    async fn the_first_page_of_a_long_game_comes_long_before_the_last() {
        let setup = commander_fuzz_setup(4, 7).unwrap();
        let events = play_game(setup.clone(), 7).unwrap().events;
        assert!(events.len() > 5_000, "{}", events.len());
        let clock = Instant::now();
        let build = ReplayBuild::start(setup, events, PlayerId::from_index(1), 2);
        build.page(0).await.unwrap();
        let first = clock.elapsed();
        all_pages(&build).await;
        let all = clock.elapsed();
        assert!(first * 3 < all, "first page {first:?}, all {all:?}");
    }

    #[test]
    fn the_cache_builds_a_seat_once_and_drops_the_least_lately_asked() {
        let setup = fuzz_setup(2, 1);
        let events = play_game(setup.clone(), 1).unwrap().events;
        let start = |seat: usize| {
            let (setup, events) = (setup.clone(), events.clone());
            move || ReplayBuild::start(setup, events, PlayerId::from_index(seat), 1)
        };
        let (a, b) = (GameId::random(), GameId::random());
        let cache = ReplayCache::new(usize::MAX);
        let built = cache.get_or_start(a, PlayerId::from_index(0), start(0));
        let again = cache.get_or_start(a, PlayerId::from_index(0), || unreachable!("built twice"));
        assert!(Arc::ptr_eq(&built, &again));
        cache.get_or_start(a, PlayerId::from_index(1), start(1));
        assert_eq!(cache.len(), 2);

        let tight = ReplayCache::new(0);
        let first = tight.get_or_start(a, PlayerId::from_index(0), start(0));
        while !first.done() {
            std::thread::yield_now();
        }
        tight.get_or_start(b, PlayerId::from_index(0), start(0));
        assert_eq!(tight.len(), 1);
        assert!(tight.get(a, PlayerId::from_index(0)).is_none());
        assert!(tight.get(b, PlayerId::from_index(0)).is_some());
    }
}
