//! A stopwatch for limits that must hold on a busy computer: it counts the processor time of its thread, or the time the
//! thread was awake, and never the time it stood in line behind other programs.

use std::thread::ThreadId;
use std::time::{Duration, Instant};

/// Started on one thread and read on it. Where the system keeps no such count (it is Linux's), or on another thread, it
/// counts the seconds of the clock.
#[derive(Debug, Clone, Copy)]
pub struct Stopwatch {
    wall: Instant,
    counts: Option<Counts>,
    thread: ThreadId,
}

/// What the scheduler has counted for a thread since it began.
#[derive(Debug, Clone, Copy)]
struct Counts {
    /// On a processor.
    ran: Duration,
    /// Ready to run, in line for a processor.
    in_line: Duration,
}

/// The counts of this thread: "<nanoseconds run> <nanoseconds in line> <turns>".
fn counts() -> Option<Counts> {
    let line = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let mut fields = line.split_whitespace().map(str::parse);
    let mut next = || fields.next()?.ok().map(Duration::from_nanos);
    Some(Counts {
        ran: next()?,
        in_line: next()?,
    })
}

impl Stopwatch {
    /// A stopwatch that starts now.
    pub fn start() -> Self {
        Stopwatch {
            wall: Instant::now(),
            counts: counts(),
            thread: std::thread::current().id(),
        }
    }

    /// The counts at the start and now, on the thread the stopwatch was started on.
    fn both(&self) -> Option<(Counts, Counts)> {
        (self.thread == std::thread::current().id())
            .then(|| Some((self.counts?, counts()?)))
            .flatten()
            // A system that keeps the file but not the counts leaves them at zero.
            .filter(|(_, now)| !now.ran.is_zero())
    }

    /// The processor time this thread used since the start: the measure of work.
    pub fn worked(&self) -> Duration {
        self.both().map_or_else(
            || self.wall.elapsed(),
            |(start, now)| now.ran.saturating_sub(start.ran),
        )
    }

    /// The time since the start without what this thread stood in line for a processor: the measure of a wait, such as an
    /// answer that must not stand behind a lock.
    pub fn awake(&self) -> Duration {
        let wall = self.wall.elapsed();
        self.both().map_or(wall, |(start, now)| {
            wall.saturating_sub(now.in_line.saturating_sub(start.in_line))
        })
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a stopwatch counts the work of its own thread, a sleep only as time awake, and neither the work of other
    //! threads nor the time it stands in line behind them.
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Works until this thread has used `time` of a processor.
    fn work(time: Duration) {
        let start = Stopwatch::start();
        while start.worked() < time {
            std::hint::black_box((0..10_000_u64).sum::<u64>());
        }
    }

    #[test]
    fn work_counts_and_a_sleep_is_only_time_awake() {
        let watch = Stopwatch::start();
        std::thread::sleep(Duration::from_millis(150));
        assert!(
            watch.worked() < Duration::from_millis(100),
            "{:?}",
            watch.worked()
        );
        assert!(
            watch.awake() >= Duration::from_millis(100),
            "{:?}",
            watch.awake()
        );
        work(Duration::from_millis(60));
        assert!(watch.worked() >= Duration::from_millis(60));
        assert!(watch.awake() >= Duration::from_millis(160));
    }

    #[test]
    fn a_crowd_of_other_threads_costs_the_stopwatch_nothing() {
        let done = AtomicBool::new(false);
        let crowd = 4 * std::thread::available_parallelism().map_or(1, usize::from);
        let watch = std::thread::scope(|scope| {
            for _ in 0..crowd {
                scope.spawn(|| {
                    while !done.load(Ordering::Relaxed) {
                        std::hint::black_box((0..10_000_u64).sum::<u64>());
                    }
                });
            }
            std::thread::sleep(Duration::from_millis(20));
            let watch = Stopwatch::start();
            work(Duration::from_millis(150));
            let read = (watch.worked(), watch.awake(), watch.wall.elapsed());
            done.store(true, Ordering::Relaxed);
            read
        });
        let (worked, awake, wall) = watch;
        assert!(wall > awake, "{watch:?}: the thread stood in line");
        assert!(worked < Duration::from_millis(200), "{watch:?}");
        assert!(awake < (wall + worked) / 2, "{watch:?}");
    }

    #[test]
    fn another_thread_reads_the_clock() {
        let watch = Stopwatch::start();
        std::thread::sleep(Duration::from_millis(30));
        let read = std::thread::spawn(move || watch.worked()).join().unwrap();
        assert!(read >= Duration::from_millis(30));
    }
}
