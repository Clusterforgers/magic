//! Stopping work that nobody waits for any more: a thread cannot be ended from outside, so the loops that can run long
//! ([`check`]) ask whether the work around them ([`until`]) was given up, and leave it by unwinding, as incremental
//! compilers cancel a query. What the work was changing is dropped with it; the caller that keeps the thread catches the
//! halt ([`caught`]). What the work spends is counted beside the clock ([`spend`]), so a work without a clock can be given
//! up at the same place every time ([`Halt::after`]).

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// When a work halts: once a flag is raised, at a time, or after so much work.
#[derive(Debug, Clone, Default)]
pub struct Halt {
    flags: Vec<Arc<AtomicBool>>,
    at: Option<Instant>,
    /// The count of [`spent`] it halts at.
    spent: Option<u64>,
}

/// What a halted work unwinds with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Halted;

impl Halt {
    /// A halt once `flag` is raised.
    pub fn when(flag: Arc<AtomicBool>) -> Halt {
        Halt {
            flags: vec![flag],
            at: None,
            spent: None,
        }
    }

    /// A halt at `at`.
    pub const fn at(at: Instant) -> Halt {
        Halt {
            flags: Vec::new(),
            at: Some(at),
            spent: None,
        }
    }

    /// A halt once [`spent`] has reached `spent`.
    pub const fn after(spent: u64) -> Halt {
        Halt {
            flags: Vec::new(),
            at: None,
            spent: Some(spent),
        }
    }

    /// Whether the work is to end.
    fn reached(&self) -> bool {
        self.flags.iter().any(|flag| flag.load(Ordering::Relaxed))
            || self.spent.is_some_and(|most| SPENT.get() >= most)
            || self.at.is_some_and(|at| Instant::now() >= at)
    }

    /// This halt or `other`, whichever comes first.
    #[must_use]
    pub fn and(mut self, other: &Halt) -> Halt {
        self.flags.extend(other.flags.iter().map(Arc::clone));
        self.at = earlier(self.at, other.at);
        self.spent = earlier(self.spent, other.spent);
        self
    }
}

/// The earlier of two limits, either of which may not be set.
fn earlier<T: Ord>(a: Option<T>, b: Option<T>) -> Option<T> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// What one [`check`] spends: about the work of one event.
const CHECK: u32 = 8;

/// The flags and the clock are read each time this much is spent: a check between two reads costs a few instructions.
const EVERY: u32 = 8 * CHECK;

thread_local! {
    static HALT: RefCell<Option<Halt>> = const { RefCell::new(None) };
    /// What may be spent until the halt is read; 0 while none is set.
    static LEFT: Cell<u32> = const { Cell::new(0) };
    /// What [`LEFT`] was last filled to.
    static FILLED: Cell<u32> = const { Cell::new(0) };
    /// What was spent on this thread before [`LEFT`] was last filled.
    static SPENT: Cell<u64> = const { Cell::new(0) };
}

/// Counts what was spent since the last time and lets `left` be spent until the halt is read.
fn fill(left: u32) {
    SPENT.set(spent());
    FILLED.set(left);
    LEFT.set(left);
}

/// What the works with a halt around them have spent on this thread: the same for the same work, whatever the clock says.
pub fn spent() -> u64 {
    SPENT.get() + u64::from(FILLED.get() - LEFT.get())
}

/// Runs `work` on this thread so that every [`check`] in it ends it once `halt` (or one already set) has come.
pub fn until<T>(halt: Halt, work: impl FnOnce() -> T) -> T {
    /// Puts the halt that was set before back, also when `work` is halted.
    struct Restore(Option<Halt>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let before = self.0.take();
            fill(u32::from(before.is_some()));
            HALT.with(|slot| *slot.borrow_mut() = before);
        }
    }
    let before = HALT.with(|slot| slot.borrow().clone());
    let inner = match before.as_ref() {
        Some(outer) => halt.and(outer),
        None => halt,
    };
    HALT.with(|slot| *slot.borrow_mut() = Some(inner));
    // The first check reads it.
    fill(1);
    let _restore = Restore(before);
    work()
}

/// Ends the work around it by unwinding with [`Halted`] once its halt has come; nothing without an [`until`] around.
#[inline]
pub fn check() {
    spend(CHECK);
}

/// [`check`] before a step that takes `work`, an eighth of an event each: a walk over a board tells how long it is, so the
/// clock is read as often among thousands of permanents as at a small table.
#[inline]
pub fn spend(work: u32) {
    match LEFT.get() {
        0 => {}
        left if left > work => LEFT.set(left - work),
        left => read(work - left),
    }
}

/// [`spend`] for each of `count` things.
#[inline]
pub fn spend_on(count: usize) {
    spend(u32::try_from(count).unwrap_or(u32::MAX));
}

/// Reads the halt and unwinds when it has come; `over` was spent beyond what was left.
#[cold]
fn read(over: u32) {
    LEFT.set(0);
    fill(EVERY);
    SPENT.set(SPENT.get() + u64::from(over));
    if HALT.with(|slot| slot.borrow().as_ref().is_some_and(Halt::reached)) {
        // No panic: nothing failed, so no hook reports it.
        resume_unwind(Box::new(Halted));
    }
}

/// What `work` gives, `None` when it was halted; any other panic goes on. What `work` was changing may be part-way changed
/// and must be dropped.
pub fn caught<T>(work: impl FnOnce() -> T) -> Option<T> {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(value) => Some(value),
        Err(payload) if payload.is::<Halted>() => None,
        Err(payload) => resume_unwind(payload),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a work is halted within a few checks once a flag is raised or its time has come, by the innermost or an outer
    //! halt, the halt around it stands again afterwards, and a work with no halt or none reached runs to its end;
    //! what a work spends is counted alike each time, and a halt after so much of it ends the work at the same step.
    use std::time::Duration;

    use rstest::rstest;

    use super::*;

    /// Counts to `to`, checking at every step; `raise` raises the flag at that step.
    fn count(to: u32, raise: Option<(u32, &AtomicBool)>) -> u32 {
        let mut done = 0;
        for n in 0..to {
            if let Some((_, flag)) = raise.filter(|(at, _)| *at == n) {
                flag.store(true, Ordering::Relaxed);
            }
            check();
            done += 1;
        }
        done
    }

    #[rstest]
    #[case::never(None, Some(50))]
    #[case::at_once(Some(0), None)]
    #[case::midway(Some(5), None)]
    #[case::as_late_as_it_can(Some(50 - EVERY / CHECK), None)]
    #[case::after_the_end(Some(50), Some(50))]
    fn a_raised_flag_ends_the_work(#[case] at: Option<u32>, #[case] ends: Option<u32>) {
        let flag = Arc::new(AtomicBool::new(false));
        let raise = at.map(|at| (at, &*flag));
        let work = || until(Halt::when(Arc::clone(&flag)), || count(50, raise));
        assert_eq!(caught(work), ends);
        assert_eq!(count(3, None), 3, "no halt is left on the thread");
    }

    #[rstest]
    #[case::outer_flag(true, false)]
    #[case::inner_time(false, true)]
    #[case::neither(false, false)]
    fn the_first_of_two_halts_counts(#[case] outer: bool, #[case] inner: bool) {
        let flag = Arc::new(AtomicBool::new(outer));
        let now = Instant::now();
        let at = if inner {
            now
        } else {
            now + Duration::from_secs(600)
        };
        let ended = caught(|| {
            until(Halt::when(flag), || {
                let nested = caught(|| until(Halt::at(at), || count(1, None)));
                (nested, 1)
            })
        });
        let expected = (!outer && !inner).then_some(1);
        assert_eq!(ended, Some((expected, 1)));
    }

    #[rstest]
    #[case::small_steps(1, 100)]
    #[case::checks(CHECK, 640)]
    #[case::long_walks(5_000, 60_000)]
    fn a_work_is_given_up_at_the_same_step(#[case] step: u32, #[case] most: u64) {
        let run = || {
            let mut done = 0u64;
            let begun = spent();
            let ended = caught(|| {
                until(Halt::after(begun + most), || {
                    for _ in 0..1_000 {
                        spend(step);
                        done += 1;
                    }
                });
            });
            assert!(ended.is_none());
            (done, spent() - begun)
        };
        let (done, cost) = run();
        assert_eq!(run(), (done, cost));
        let step = u64::from(step);
        let (done, late) = (done * step, step + u64::from(EVERY));
        assert!(done + late >= most && done <= most + late);
        assert!(cost >= most && cost <= most + step + u64::from(EVERY));
    }

    #[test]
    fn nothing_is_counted_without_a_halt() {
        let begun = spent();
        for _ in 0..100 {
            spend(1_000);
        }
        assert_eq!(spent(), begun);
    }

    #[test]
    fn another_panic_is_not_taken_for_a_halt() {
        let other = catch_unwind(|| caught(|| resume_unwind(Box::new("other"))));
        assert!(other.is_err());
    }
}
