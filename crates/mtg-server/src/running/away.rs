//! Seats that are away (`docs/server.md`, A seat that is away): while a seat's client is gone, priority on a clock is
//! waited out the same whether the seat could act or not, and once a clock has run out on it the table waits for neither.

use mtg_core::ids::PlayerId;
use mtg_engine::Decision;
use tokio::time::Instant;

use super::{Issued, Pending, Running};
use crate::pace;
use crate::stops::Stops;
use crate::windows::Verdict;
use crate::yields::Yields;

/// Whether a seat's client is at the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Here {
    /// It is, or nobody looked yet.
    #[default]
    Yes,
    /// It went away, and no clock has run out on it since.
    Left,
    /// It went away and a clock ran out on it since.
    Missed,
}

impl Running {
    /// How `seat` stands to the table.
    fn here(&self, seat: PlayerId) -> Here {
        self.here.get(seat.index()).copied().unwrap_or_default()
    }

    /// Whether `decision` is one the absence of its seat changes: priority on a clock, at a table with a dwell. The
    /// player whose turn it is has no clock and is waited for.
    fn on_absence(&self, decision: &Decision) -> bool {
        !self.pace.dwell.is_off()
            && pace::is_priority(decision)
            && self.clock_of(decision).is_some()
    }

    /// Whether the seat of `decision` is waited for on its clock, able to act or not.
    pub(super) fn is_waited_for(&self, decision: &Decision) -> bool {
        self.here(decision.player) == Here::Left && self.on_absence(decision)
    }

    /// Whether the seat of `decision` let a clock run out while it was away, so it waits a dwell, able to act or not.
    pub(super) fn is_missed(&self, decision: &Decision) -> bool {
        self.here(decision.player) == Here::Missed && self.on_absence(decision)
    }

    /// Whether the clock of `pending` is a response clock: it was sent, or its seat is away and waited for.
    pub(super) fn on_clock(&self, pending: &Pending) -> bool {
        !pending.hidden || self.is_waited_for(&pending.decision)
    }

    /// Notes which seats have a client. A dwell that runs for a seat that just went becomes the clock a question would
    /// have had since the same moment; one that was over beside the round counts as the pass it stands for.
    pub(crate) fn note_here(&mut self, connected: &[PlayerId]) {
        for index in 0..self.here.len() {
            let seat = PlayerId::from_index(index);
            if connected.contains(&seat) {
                self.here[index] = Here::Yes;
            } else if self.here[index] == Here::Yes {
                self.here[index] = Here::Left;
                self.goes(seat);
            }
        }
    }

    fn goes(&mut self, seat: PlayerId) {
        let now = Instant::now();
        let clock = self
            .pending
            .as_ref()
            .filter(|p| p.hidden && p.decision.player == seat && self.is_waited_for(&p.decision))
            .and_then(|p| Some(p.asked + self.clock_of(&p.decision)?));
        if let (Some(due), Some(pending)) = (clock, &mut self.pending) {
            pending.due = Some(due);
        }
        for ahead in &mut self.ahead {
            if ahead.hidden
                && ahead.decision.player == seat
                && ahead.due.is_some_and(|due| due <= now)
            {
                ahead.given = Some((pace::pass(), now));
            }
        }
    }

    /// Notes that a clock ran out on `seat`, if it is away.
    pub(super) fn misses(&mut self, seat: PlayerId) {
        if let Some(here) = self
            .here
            .get_mut(seat.index())
            .filter(|here| **here == Here::Left)
        {
            *here = Here::Missed;
        }
    }

    /// `seat`'s client is back: what waits for the seat is asked if the rules ask it now, else waits out a dwell. Nothing
    /// is sent, since the seat is told its question as it joins.
    pub(crate) fn comes_back(&mut self, seat: PlayerId, stops: &Stops, yields: &Yields) {
        let Some(here) = self.here.get_mut(seat.index()) else {
            return;
        };
        if std::mem::take(here) == Here::Yes {
            return;
        }
        let now = Instant::now();
        let hidden = |p: &&Pending| p.hidden && p.decision.player == seat;
        if let Some(decision) = self
            .pending
            .as_ref()
            .filter(hidden)
            .map(|p| p.decision.clone())
        {
            let asks = self.rules(&decision, stops, &mut yields.clone()).0 == Verdict::Ask;
            let clock = self.clock_of(&decision).filter(|_| asks);
            let shown = clock.map(|span| self.pace.shown_after(span));
            let wait = self.waits.wait(seat);
            if let Some(pending) = &mut self.pending {
                pending.asked = now;
                pending.hidden = !asks;
                pending.due = if asks {
                    clock.and_then(|span| now.checked_add(span))
                } else {
                    now.checked_add(wait)
                };
                pending.shown_at = shown
                    .filter(|delay| !delay.is_zero())
                    .and_then(|delay| now.checked_add(delay));
            }
        }
        if let Some(at) = self
            .ahead
            .iter()
            .position(|p| hidden(&p) && p.given.is_none())
        {
            let decision = self.ahead[at].decision.clone();
            if self.rules(&decision, stops, &mut yields.clone()).0 == Verdict::Ask {
                let ahead = &mut self.ahead[at];
                ahead.asked = now;
                ahead.hidden = false;
                ahead.due = None;
            }
        }
    }

    /// The seat the game waits for on its clock without asking it, and the time it has: news once a wait.
    pub(crate) fn waits_unasked(&mut self) -> Option<(PlayerId, Option<u64>)> {
        let pending = self
            .pending
            .as_ref()
            .filter(|p| p.hidden && self.is_waited_for(&p.decision))?;
        let (id, seat) = (pending.id, pending.decision.player);
        if self.told_wait.replace(id) == Some(id) {
            return None;
        }
        Some((seat, self.time_left(seat)))
    }

    /// Whether the table holds a pass `seat` gave before it had priority.
    pub(crate) fn holds_pass(&self, seat: PlayerId) -> bool {
        self.passed_ahead(seat) && self.engine.state().is_alive(seat)
    }

    /// The seats whose [`holds_pass`](Running::holds_pass) changed since this was last asked, with what it is now.
    pub(crate) fn held_news(&mut self) -> Vec<(PlayerId, bool)> {
        let mut news = Vec::new();
        for index in 0..self.told_held.len() {
            let seat = PlayerId::from_index(index);
            let held = self.holds_pass(seat);
            if std::mem::replace(&mut self.told_held[index], held) != held {
                news.push((seat, held));
            }
        }
        news
    }

    /// Opens the question again that `seat` answered with a pass before it had priority; `None` when no such pass waits.
    /// It has a new id, so a second press on the way to the old one is no pass of it.
    pub(crate) fn release_pass(&mut self, seat: PlayerId) -> Option<Issued> {
        if !self.holds_pass(seat) {
            return None;
        }
        let ahead = self.ahead.iter_mut().find(|p| p.decision.player == seat)?;
        self.last_id += 1;
        ahead.id = mtg_protocol::DecisionId(self.last_id);
        ahead.given = None;
        Some(Issued {
            id: ahead.id,
            decision: ahead.decision.clone(),
            deadline_ms: None,
            show_after_ms: None,
        })
    }

    /// The time a wait that starts now lasts for `decision`: the clock of a seat that is away, else `dwell`.
    pub(super) fn wait_for(
        &self,
        decision: &Decision,
        dwell: std::time::Duration,
    ) -> std::time::Duration {
        let clock = self
            .clock_of(decision)
            .filter(|_| self.is_waited_for(decision));
        clock.unwrap_or(dwell)
    }
}
