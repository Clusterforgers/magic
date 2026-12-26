//! Work on many cards at once: the cards share the cores, each core taking the next card when it is done with one, since
//! a few cards take a thousand times as long as most.

use std::panic::resume_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The cores of this computer.
pub fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// `f` over `items` on every core, in the order of `items`; a panic in `f` is raised again in the caller.
pub fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    par_map_on(cores(), items, f)
}

/// [`par_map`] on `threads` threads, the caller's own when one is enough.
pub fn par_map_on<T: Sync, R: Send>(
    threads: usize,
    items: &[T],
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let threads = threads.min(items.len());
    if threads <= 1 {
        return items.iter().map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(index) else {
                            break out;
                        };
                        out.push((index, f(item)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_else(|panic| resume_unwind(panic)))
            .collect()
    });
    done.sort_unstable_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    //! Goal: every item is worked on once and stands in its place whatever the threads, and a panic reaches the caller.
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use rstest::rstest;

    #[rstest]
    fn the_results_stand_in_the_order_of_the_items(
        #[values(0, 1, 2, 7, 100)] items: usize,
        #[values(0, 1, 3, 16)] threads: usize,
    ) {
        let items: Vec<usize> = (0..items).collect();
        let calls = AtomicUsize::new(0);
        let doubled = par_map_on(threads, &items, |item| {
            calls.fetch_add(1, Ordering::Relaxed);
            std::thread::sleep(std::time::Duration::from_micros((item % 3) as u64 * 50));
            item * 2
        });
        assert_eq!(
            doubled,
            items.iter().map(|item| item * 2).collect::<Vec<_>>()
        );
        assert_eq!(calls.into_inner(), items.len());
    }

    #[rstest]
    fn a_panic_is_the_callers(#[values(1, 4)] threads: usize) {
        let items: Vec<usize> = (0..20).collect();
        let panic = std::panic::catch_unwind(|| {
            par_map_on(threads, &items, |item| assert!(*item != 13, "item {item}"))
        })
        .unwrap_err();
        assert_eq!(panic.downcast_ref::<String>().unwrap(), "item 13");
    }
}
