//! The threads games compute on ([server.md](../../../docs/server.md), Game work).
//!
//! A game's work is a future its actor hands over whole. Each poll of it runs on a blocking thread in one of the pool's
//! slots, never on the runtime's workers, and a wait for the database holds no slot. A thread cannot be stopped from
//! outside, so one that computes past [`WorkLimits::notice`] gives its slot to a spare thread, and the work one game
//! gives up at [`WorkLimits::limit`] runs on beside the pool until the next loop that asks whether to halt
//! ([`mtg_core::halt`]).

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

use mtg_core::halt::{self, Halt};
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore};

use crate::game_id::GameId;

/// How long a work whose move is just being saved is left before it is asked again whether it may be given up.
const ASK_AGAIN: Duration = Duration::from_millis(50);

/// How much a game may compute, and on how many threads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkLimits {
    /// Threads that compute for games at once.
    pub threads: usize,
    /// Threads past [`notice`](WorkLimits::notice) whose slot another thread takes; one more keeps its slot.
    pub spare: usize,
    /// The computing time after which the table is told that it is working on a move.
    pub notice: Duration,
    /// The computing time after which a move is given up and the game goes back to the state before it.
    pub limit: Duration,
    /// Given-up works of one game that may still run before its moves are refused unheard.
    pub lost_per_game: usize,
    /// The events the log of a game may hold; a game with more takes no play until some are taken back.
    pub events: usize,
    /// Called on the game's thread before each stretch of its work, so a test can slow one game down.
    pub probe: Option<Probe>,
}

impl Default for WorkLimits {
    fn default() -> Self {
        WorkLimits {
            threads: std::thread::available_parallelism()
                .map_or(2, std::num::NonZero::get)
                .max(2),
            spare: 8,
            notice: Duration::from_secs(1),
            limit: Duration::from_secs(15),
            lost_per_game: 2,
            events: 250_000,
            probe: None,
        }
    }
}

/// What a test runs on a game's thread before its work.
#[derive(Clone)]
pub struct Probe(Arc<dyn Fn(GameId) + Send + Sync>);

impl Probe {
    /// A probe that calls `run` with the game whose work is about to start.
    pub fn new(run: impl Fn(GameId) + Send + Sync + 'static) -> Probe {
        Probe(Arc::new(run))
    }
}

impl fmt::Debug for Probe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Probe")
    }
}

impl PartialEq for Probe {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Probe {}

/// What the pool's threads do right now, as `/healthz` tells it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PoolHealth {
    /// Threads that compute past the notice, the given-up ones included.
    pub slow: usize,
    /// Threads whose work was given up and that still run.
    pub lost: usize,
    /// Slots held by slow threads for want of a spare one.
    pub held: usize,
    /// Slots of the pool.
    pub threads: usize,
}

impl PoolHealth {
    /// Whether slow threads hold every slot, so no game can move: only a restart frees them for certain.
    pub fn is_stuck(&self) -> bool {
        self.held >= self.threads
    }
}

/// The threads every game of a server computes on. Cheap to clone.
#[derive(Debug, Clone)]
pub struct GamePool {
    shared: Arc<Shared>,
}

#[derive(Debug)]
struct Shared {
    limits: WorkLimits,
    slots: Arc<Semaphore>,
    counts: Mutex<PoolHealth>,
}

impl GamePool {
    /// A pool of `limits.threads` slots (at least one).
    pub fn new(limits: WorkLimits) -> GamePool {
        let threads = limits.threads.max(1);
        GamePool {
            shared: Arc::new(Shared {
                slots: Arc::new(Semaphore::new(threads)),
                counts: Mutex::new(PoolHealth {
                    threads,
                    ..PoolHealth::default()
                }),
                limits,
            }),
        }
    }

    /// The limits the pool keeps.
    pub(crate) fn limits(&self) -> &WorkLimits {
        &self.shared.limits
    }

    /// What the threads do right now.
    pub fn health(&self) -> PoolHealth {
        *self.counts()
    }

    fn counts(&self) -> MutexGuard<'_, PoolHealth> {
        // Every change is one assignment, so a poisoned lock is still sound.
        self.shared
            .counts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The pool as `game` uses it.
    pub(crate) fn for_game(&self, game: GameId) -> GameWork {
        GameWork {
            pool: self.clone(),
            game,
            lost: Arc::new(AtomicUsize::new(0)),
            limit: self.shared.limits.limit,
        }
    }
}

/// How a work ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome<T> {
    /// It finished.
    Done(T),
    /// It passed the limit and was given up; its thread may still run.
    GivenUp,
    /// It panicked with this message.
    Failed(String),
}

/// The works of one game, one at a time.
#[derive(Debug, Clone)]
pub(crate) struct GameWork {
    pool: GamePool,
    game: GameId,
    /// Given-up works of the game whose threads still run.
    lost: Arc<AtomicUsize>,
    /// The computing time after which a work is given up.
    limit: Duration,
}

impl GameWork {
    /// The same game with `times` the limit for its works, for one nobody waits for.
    #[must_use]
    pub(crate) fn patient(&self, times: u32) -> GameWork {
        GameWork {
            limit: self.limit.saturating_mul(times),
            ..self.clone()
        }
    }

    /// The events the log of the game may hold.
    pub(crate) fn most_events(&self) -> usize {
        self.pool.shared.limits.events
    }

    /// Whether as many given-up works of the game still run as may before its moves are refused.
    pub(crate) fn overrun(&self) -> bool {
        self.lost.load(Ordering::SeqCst) >= self.pool.shared.limits.lost_per_game.max(1)
    }

    /// Like [`overrun`](GameWork::overrun) at twice the count, for a client that only wants to see the table.
    pub(crate) fn overrun_twice(&self) -> bool {
        self.lost.load(Ordering::SeqCst) >= self.pool.shared.limits.lost_per_game.max(1) * 2
    }

    /// Runs `work` on the pool's threads. `told` is called once when it computes past the notice; past the limit
    /// `may_give_up` decides whether it is given up, and is asked again until it agrees or the work ends.
    pub(crate) async fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = T> + Send + 'static,
        mut told: impl FnMut(),
        may_give_up: impl Fn() -> bool,
    ) -> Outcome<T> {
        let limits = &self.pool.shared.limits;
        let mut work: Pin<Box<dyn Future<Output = T> + Send>> = Box::pin(work);
        let bell = Arc::new(Bell(Notify::new()));
        let waker = Waker::from(Arc::clone(&bell));
        let mut spent = Duration::ZERO;
        let mut noticed = false;
        // Raised once the work is given up, so its thread ends at the next loop that asks.
        let given_up = Arc::new(AtomicBool::new(false));
        loop {
            // The semaphore is never closed.
            let Ok(slot) = Arc::clone(&self.pool.shared.slots).acquire_owned().await else {
                return Outcome::Failed("the pool is closed".to_owned());
            };
            let shift = Arc::new(Shift::new(self, slot));
            let on_thread = (Arc::clone(&shift), waker.clone());
            let (probe, game) = (limits.probe.clone(), self.game);
            let begun = Instant::now();
            let halt = Halt::when(Arc::clone(&given_up));
            let mut thread = tokio::task::spawn_blocking(move || {
                let (shift, waker) = on_thread;
                let _shift = Leaving(shift);
                if let Some(Probe(run)) = probe {
                    run(game);
                }
                let polled = halt::until(halt, || {
                    work.as_mut().poll(&mut Context::from_waker(&waker))
                });
                (work, polled)
            });
            if noticed {
                shift.is_slow();
            }
            let ended = loop {
                let mark = if noticed { self.limit } else { limits.notice };
                let left = mark.saturating_sub(spent + begun.elapsed());
                tokio::select! {
                    biased;
                    ended = &mut thread => break ended,
                    () = tokio::time::sleep(left) => {}
                }
                if spent + begun.elapsed() < mark {
                    continue;
                }
                if !noticed {
                    noticed = true;
                    shift.is_slow();
                    told();
                } else if !may_give_up() {
                    tokio::time::sleep(ASK_AGAIN).await;
                } else if shift.is_lost() {
                    given_up.store(true, Ordering::Relaxed);
                    return Outcome::GivenUp;
                } else {
                    // It ended just now, after it was given up: its result counts no more.
                    let _ = (&mut thread).await;
                    return Outcome::GivenUp;
                }
            };
            spent += begun.elapsed();
            match ended {
                Err(error) => return Outcome::Failed(error.to_string()),
                Ok((_, Poll::Ready(value))) => return Outcome::Done(value),
                Ok((pending, Poll::Pending)) => {
                    work = pending;
                    bell.0.notified().await;
                }
            }
        }
    }
}

/// Wakes a work that waits, also when it is woken while its poll still runs.
struct Bell(Notify);

impl Wake for Bell {
    fn wake(self: Arc<Self>) {
        self.0.notify_one();
    }
}

/// One poll of a work on its thread: the slot it holds and how it is counted.
struct Shift {
    pool: GamePool,
    lost_of_game: Arc<AtomicUsize>,
    state: Mutex<ShiftState>,
}

#[derive(Default)]
struct ShiftState {
    /// The slot, until a spare thread took it or the thread ended.
    slot: Option<OwnedSemaphorePermit>,
    stage: Stage,
    /// Whether the thread is slow and keeps its slot for want of a spare one.
    held: bool,
}

/// How far a thread is with its work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Quick,
    Slow,
    Lost,
    Over,
}

impl Shift {
    fn new(work: &GameWork, slot: OwnedSemaphorePermit) -> Shift {
        Shift {
            pool: work.pool.clone(),
            lost_of_game: Arc::clone(&work.lost),
            state: Mutex::new(ShiftState {
                slot: Some(slot),
                ..ShiftState::default()
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, ShiftState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The thread is past the notice: another takes its slot while the pool has spare ones.
    fn is_slow(&self) {
        let mut state = self.state();
        if state.stage != Stage::Quick {
            return;
        }
        state.stage = Stage::Slow;
        let mut counts = self.pool.counts();
        counts.slow += 1;
        if counts.slow - counts.held <= self.pool.shared.limits.spare {
            drop(state.slot.take());
        } else {
            state.held = true;
            counts.held += 1;
        }
    }

    /// The work is given up while its thread runs on; false when the thread has ended meanwhile.
    fn is_lost(&self) -> bool {
        self.is_slow();
        let mut state = self.state();
        if state.stage == Stage::Over {
            return false;
        }
        state.stage = Stage::Lost;
        self.pool.counts().lost += 1;
        self.lost_of_game.fetch_add(1, Ordering::SeqCst);
        true
    }

    fn ended(&self) {
        let mut state = self.state();
        let left = std::mem::replace(&mut state.stage, Stage::Over);
        let mut counts = self.pool.counts();
        counts.slow -= usize::from(matches!(left, Stage::Slow | Stage::Lost));
        counts.held -= usize::from(state.held);
        counts.lost -= usize::from(left == Stage::Lost);
        if left == Stage::Lost {
            self.lost_of_game.fetch_sub(1, Ordering::SeqCst);
        }
        drop(counts);
        drop(state.slot.take());
    }
}

/// Ends the shift when its thread leaves the work, also by a panic.
struct Leaving(Arc<Shift>);

impl Drop for Leaving {
    fn drop(&mut self) {
        self.0.ended();
    }
}

#[cfg(test)]
mod tests {
    //! Goal: works of many games share the slots and each wait for others costs none; a slow work gives its slot to a spare one until those run out, one past the limit is given up and counted until its thread ends, and one that may not be given up is waited for.
    #![allow(clippy::unwrap_used)]
    use rstest::rstest;

    use super::*;

    fn limits(threads: usize, spare: usize) -> WorkLimits {
        WorkLimits {
            threads,
            spare,
            notice: Duration::from_millis(40),
            limit: Duration::from_millis(200),
            ..WorkLimits::default()
        }
    }

    /// Holds its thread while `held`.
    fn holds(held: Arc<AtomicBool>) -> impl Future<Output = ()> + Send {
        std::future::poll_fn(move |_| {
            while held.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            Poll::Ready(())
        })
    }

    async fn until(done: impl Fn() -> bool) {
        tokio::time::timeout(Duration::from_secs(20), async {
            while !done() {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
    }

    /// Raises its flag when it is dropped: a work's own state is, however it ends.
    struct Ended(Arc<AtomicBool>);

    impl Drop for Ended {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[rstest]
    #[case::at_its_first_poll(false)]
    #[case::after_it_waited(true)]
    #[tokio::test]
    async fn a_work_given_up_ends_at_the_next_loop_that_asks(#[case] waits: bool) {
        let pool = GamePool::new(limits(1, 0));
        let work = pool.for_game(GameId::from(uuid::Uuid::from_u128(1)));
        let ended = Arc::new(AtomicBool::new(false));
        let state = Ended(Arc::clone(&ended));
        let endless = async move {
            let _state = state;
            if waits {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            loop {
                mtg_core::halt::check();
                std::hint::spin_loop();
            }
        };
        let outcome: Outcome<()> = work.run(endless, || {}, || true).await;
        assert_eq!(outcome, Outcome::GivenUp);
        until(|| ended.load(Ordering::SeqCst)).await;
        // The one slot and the game are free: the next work runs to its end.
        assert_eq!(
            work.run(async { 7 }, || {}, || true).await,
            Outcome::Done(7)
        );
    }

    #[rstest]
    #[case::one(1, 6)]
    #[case::two(2, 9)]
    #[case::more_slots_than_games(8, 3)]
    #[tokio::test]
    async fn no_more_works_compute_at_once_than_there_are_slots(
        #[case] threads: usize,
        #[case] games: u128,
    ) {
        let pool = GamePool::new(WorkLimits {
            notice: Duration::from_secs(60),
            ..limits(threads, 0)
        });
        let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let works = (0..games).map(|game| {
            let work = pool.for_game(GameId::from(uuid::Uuid::from_u128(game)));
            let (now, most) = (Arc::clone(&now), Arc::clone(&most));
            tokio::spawn(async move {
                let computes = async move {
                    for _ in 0..3 {
                        most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(3));
                        now.fetch_sub(1, Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                    game
                };
                work.run(computes, || {}, || true).await
            })
        });
        for (game, work) in works.collect::<Vec<_>>().into_iter().enumerate() {
            assert_eq!(work.await.unwrap(), Outcome::Done(game as u128));
        }
        assert!(most.load(Ordering::SeqCst) <= threads);
    }

    #[rstest]
    #[case::spares(2, 4, 3, 0)]
    #[case::a_spare_too_few(2, 2, 3, 1)]
    #[case::none(2, 0, 2, 2)]
    #[tokio::test]
    async fn slow_works_hold_slots_only_without_a_spare(
        #[case] threads: usize,
        #[case] spare: usize,
        #[case] slow: u128,
        #[case] held: usize,
    ) {
        let pool = GamePool::new(limits(threads, spare));
        let hold = Arc::new(AtomicBool::new(true));
        for game in 0..slow {
            let work = pool.for_game(GameId::from(uuid::Uuid::from_u128(game)));
            let hold = Arc::clone(&hold);
            tokio::spawn(async move { work.run(holds(hold), || {}, || true).await });
        }
        let slow = usize::try_from(slow).unwrap();
        until(|| pool.health().lost == slow).await;
        let health = PoolHealth {
            slow,
            lost: slow,
            held,
            threads,
        };
        assert_eq!(pool.health(), health);
        assert_eq!(health.is_stuck(), held == threads);
        hold.store(false, Ordering::SeqCst);
        until(|| {
            pool.health()
                == PoolHealth {
                    threads,
                    ..PoolHealth::default()
                }
        })
        .await;
        let after = pool.for_game(GameId::from(uuid::Uuid::from_u128(99)));
        assert_eq!(
            after.run(async { 1 }, || {}, || true).await,
            Outcome::Done(1)
        );
    }

    #[tokio::test]
    async fn a_work_that_may_not_be_given_up_is_waited_for() {
        let pool = GamePool::new(limits(1, 1));
        let work = pool.for_game(GameId::from(uuid::Uuid::from_u128(1)));
        let hold = Arc::new(AtomicBool::new(true));
        let (asked, told) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let may = || {
            if asked.fetch_add(1, Ordering::SeqCst) == 2 {
                hold.store(false, Ordering::SeqCst);
            }
            false
        };
        let heard = || {
            told.fetch_add(1, Ordering::SeqCst);
        };
        let outcome = work.run(holds(Arc::clone(&hold)), heard, may).await;
        assert_eq!(outcome, Outcome::Done(()));
        assert_eq!(told.load(Ordering::SeqCst), 1);
        assert!(!work.overrun());
    }
}
