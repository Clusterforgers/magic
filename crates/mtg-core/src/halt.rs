//! Stopping work that nobody waits for any more: a thread cannot be ended from outside, so the loops that can run long
//! ([`check`]) ask whether the work around them ([`until`]) was given up, and leave it by unwinding, as incremental
//! compilers cancel a query. What the work was changing is dropped with it; the caller that keeps the thread catches the
//! halt ([`caught`]).

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// When a work halts: once a flag is raised, or at a time.
#[derive(Debug, Clone, Default)]
pub struct Halt {
    flags: Vec<Arc<AtomicBool>>,
    at: Option<Instant>,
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
        }
    }

    /// A halt at `at`.
    pub const fn at(at: Instant) -> Halt {
        Halt {
            flags: Vec::new(),
            at: Some(at),
        }
    }

    /// Whether the work is to end.
    fn reached(&self) -> bool {
        self.flags.iter().any(|flag| flag.load(Ordering::Relaxed))
            || self.at.is_some_and(|at| Instant::now() >= at)
    }

    /// This halt or `outer`, whichever comes first.
    fn within(mut self, outer: Option<&Halt>) -> Halt {
        if let Some(outer) = outer {
            self.flags.extend(outer.flags.iter().map(Arc::clone));
            self.at = match (self.at, outer.at) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
        }
        self
    }
}

/// Every this many checks the flags and the clock are read: a check between two reads costs a few instructions.
const EVERY: u32 = 8;

thread_local! {
    static HALT: RefCell<Option<Halt>> = const { RefCell::new(None) };
    /// The checks left until the halt is read; 0 while none is set.
    static LEFT: Cell<u32> = const { Cell::new(0) };
}

/// Runs `work` on this thread so that every [`check`] in it ends it once `halt` (or one already set) has come.
pub fn until<T>(halt: Halt, work: impl FnOnce() -> T) -> T {
    /// Puts the halt that was set before back, also when `work` is halted.
    struct Restore(Option<Halt>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let before = self.0.take();
            LEFT.set(u32::from(before.is_some()));
            HALT.with(|slot| *slot.borrow_mut() = before);
        }
    }
    let before = HALT.with(|slot| slot.borrow().clone());
    let inner = halt.within(before.as_ref());
    HALT.with(|slot| *slot.borrow_mut() = Some(inner));
    // The first check reads it.
    LEFT.set(1);
    let _restore = Restore(before);
    work()
}

/// Ends the work around it by unwinding with [`Halted`] once its halt has come; nothing without an [`until`] around.
#[inline]
pub fn check() {
    match LEFT.get() {
        0 => {}
        1 => read(),
        left => LEFT.set(left - 1),
    }
}

/// Reads the halt and unwinds when it has come.
#[cold]
fn read() {
    LEFT.set(EVERY);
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
    //! Goal: a work is halted within `EVERY` checks once a flag is raised or its time has come, by the innermost or an outer
    //! halt, the halt around it stands again afterwards, and a work with no halt or none reached runs to its end.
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
    #[case::as_late_as_it_can(Some(50 - EVERY), None)]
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

    #[test]
    fn another_panic_is_not_taken_for_a_halt() {
        let other = catch_unwind(|| caught(|| resume_unwind(Box::new("other"))));
        assert!(other.is_err());
    }
}
