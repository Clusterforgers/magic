//! The log of an engine: the events so far, which copies of the game share. A copy made to look ahead holds only what it
//! adds, so a playout costs what it plays and not what the game played before it.

use std::sync::{Arc, OnceLock};

use crate::events::Event;

/// Every event of a game in order.
#[derive(Debug, Clone, Default)]
pub(crate) struct Log {
    /// The events up to the last settled step, shared with the copies made since.
    old: Arc<Vec<Event>>,
    /// Those after them.
    fresh: Vec<Event>,
    /// Both in one piece, once someone asked for that while both hold events.
    whole: OnceLock<Arc<Vec<Event>>>,
}

impl From<Vec<Event>> for Log {
    fn from(events: Vec<Event>) -> Self {
        Log {
            old: Arc::new(events),
            ..Log::default()
        }
    }
}

impl Extend<Event> for Log {
    fn extend<T: IntoIterator<Item = Event>>(&mut self, events: T) {
        self.whole.take();
        self.fresh.extend(events);
    }
}

impl Log {
    /// How many events there are.
    pub(crate) fn len(&self) -> usize {
        self.old.len() + self.fresh.len()
    }

    /// How many events the answer under way has made so far.
    pub(crate) fn recent(&self) -> usize {
        self.fresh.len()
    }

    /// Adds `event`.
    pub(crate) fn push(&mut self, event: Event) {
        self.whole.take();
        self.fresh.push(event);
    }

    /// Every event in one piece.
    pub(crate) fn all(&self) -> &[Event] {
        if self.fresh.is_empty() {
            return &self.old;
        }
        if self.old.is_empty() {
            return &self.fresh;
        }
        self.whole
            .get_or_init(|| Arc::new(self.iter().cloned().collect()))
    }

    /// Every event, oldest first.
    pub(crate) fn iter(&self) -> impl DoubleEndedIterator<Item = &Event> + Clone {
        self.old.iter().chain(&self.fresh)
    }

    /// The events from `from` on, none past the end.
    pub(crate) fn since(&self, from: usize) -> &[Event] {
        match from.checked_sub(self.old.len()) {
            Some(from) => self.fresh.get(from..).unwrap_or_default(),
            None => self.all().get(from..).unwrap_or_default(),
        }
    }

    /// Whether every event from `from` on is as `holds` asks; `false` past the end.
    pub(crate) fn since_all(&self, from: usize, holds: impl Fn(&Event) -> bool) -> bool {
        from <= self.len() && self.iter().rev().take(self.len() - from).all(holds)
    }

    /// The events before `to`, oldest first.
    pub(crate) fn before(&self, to: usize) -> impl Iterator<Item = &Event> {
        self.iter().take(to)
    }

    /// Cuts the log to its first `len` events.
    pub(crate) fn truncate(&mut self, len: usize) {
        self.split_off(len);
    }

    /// Cuts the log to its first `at` events and returns the others.
    pub(crate) fn split_off(&mut self, at: usize) -> Vec<Event> {
        self.whole.take();
        if let Some(at) = at.checked_sub(self.old.len()) {
            return self.fresh.split_off(at.min(self.fresh.len()));
        }
        let mut cut = if let Some(old) = Arc::get_mut(&mut self.old) {
            old.split_off(at)
        } else {
            let (kept, cut) = self.old.split_at(at);
            let (kept, cut) = (kept.to_vec(), cut.to_vec());
            self.old = Arc::new(kept);
            cut
        };
        cut.append(&mut self.fresh);
        cut
    }

    /// Takes the events of a finished step to the old ones, unless a copy of the game shares those.
    pub(crate) fn settle(&mut self) {
        if self.fresh.is_empty() {
            return;
        }
        if let Some(old) = Arc::get_mut(&mut self.old) {
            old.append(&mut self.fresh);
            self.whole.take();
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a log reads, grows and is cut like one list wherever its settled part ends, and a copy neither sees nor changes what the other adds.
    use proptest::prelude::*;

    use super::*;

    /// One thing done to a log: what, and a number for it.
    fn steps() -> impl Strategy<Value = Vec<(u8, usize)>> {
        prop::collection::vec((0u8..6, 0usize..40), 1..40)
    }

    fn event(number: usize) -> Event {
        Event::PriorityPassed {
            player: mtg_core::ids::PlayerId::from_index(number % 7),
        }
    }

    fn same(log: &Log, list: &[Event]) -> Result<(), TestCaseError> {
        prop_assert_eq!(log.len(), list.len());
        prop_assert!(log.iter().eq(list) && log.iter().rev().eq(list.iter().rev()));
        for from in [0, list.len() / 2, list.len(), list.len() + 1] {
            prop_assert_eq!(log.since(from), list.get(from..).unwrap_or_default());
            prop_assert!(log.before(from).eq(list.iter().take(from)));
            prop_assert_eq!(log.since_all(from, |_| true), from <= list.len());
        }
        prop_assert_eq!(log.all(), list);
        Ok(())
    }

    proptest! {
        #[test]
        fn a_log_is_a_list(steps in steps()) {
            let (mut log, mut list) = (Log::default(), Vec::new());
            let mut copies: Vec<(Log, Vec<Event>)> = Vec::new();
            for (what, number) in steps {
                match what {
                    0 => {
                        log.push(event(number));
                        list.push(event(number));
                    }
                    1 => {
                        log.extend((0..number).map(event));
                        list.extend((0..number).map(event));
                    }
                    2 => {
                        let at = number.min(list.len());
                        prop_assert_eq!(log.split_off(at), list.split_off(at));
                    }
                    3 => copies.push((log.clone(), list.clone())),
                    4 => copies.truncate(number / 20),
                    _ => log.settle(),
                }
                same(&log, &list)?;
            }
            for (copy, was) in &mut copies {
                same(copy, was)?;
                copy.push(event(1));
                was.push(event(1));
                same(copy, was)?;
            }
            same(&log, &list)?;
        }
    }
}
