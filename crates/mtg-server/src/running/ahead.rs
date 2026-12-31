//! Seats that wait side by side (`docs/server.md`, Waiting side by side): once the first seat of a round of priority has
//! passed, every seat after it is asked, or begins its dwell, at the same moment. What a seat answers ahead of its turn
//! is held until it has priority, so the game moves as if each had been asked in turn.

use mtg_core::ids::PlayerId;
use mtg_engine::{Answer, Decision, Engine};
use mtg_protocol::{DecisionId, ErrorCode};
use tokio::time::Instant;

use super::{Issued, Pending, Rejection, Running, millis};
use crate::pace;
use crate::stops::Stops;
use crate::windows::Verdict;
use crate::yields::Yields;

/// What changed about the questions asked ahead: what their seats alone are told.
#[derive(Debug, Default)]
pub(crate) struct AheadNews {
    /// The seats asked now.
    pub(crate) issued: Vec<Issued>,
    /// The questions that count no more.
    pub(crate) withdrawn: Vec<Withdrawn>,
}

/// A question asked ahead that is open no more because its round ended or its seat is passed for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Withdrawn {
    pub(crate) seat: PlayerId,
    pub(crate) id: DecisionId,
    /// Whether the seat had answered it with a play, which is dropped.
    pub(crate) played: bool,
}

/// An answer given ahead whose seat holds priority now.
#[derive(Debug)]
pub(crate) struct Held {
    pub(crate) seat: PlayerId,
    pub(crate) id: DecisionId,
    pub(crate) answer: Answer,
    /// When the seat gave it.
    pub(crate) at: Instant,
}

/// The withdrawal of `ahead`, if its seat has to hear of it: a wait was never told, and a seat that passed is done.
fn withdrawal(ahead: &Pending) -> Option<Withdrawn> {
    let played = match &ahead.given {
        Some((answer, _)) if *answer == pace::pass() => return None,
        given => given.is_some(),
    };
    (!ahead.hidden).then_some(Withdrawn {
        seat: ahead.decision.player,
        id: ahead.id,
        played,
    })
}

impl Running {
    /// Every question that was sent to its seat, those asked ahead included.
    pub(super) fn asked(&self) -> impl Iterator<Item = &Pending> {
        self.all().chain(&self.ahead).filter(|p| !p.hidden)
    }

    /// Whether the seats asked ahead are those of the round the game is in.
    fn in_ahead_round(&self) -> bool {
        !self.ahead.is_empty() && self.ahead_round == self.engine.round_began()
    }

    /// What `seat` was asked, or waits at, ahead of its turn in this round.
    fn ahead_of(&self, seat: PlayerId) -> Option<&Pending> {
        let found = self.ahead.iter().find(|p| p.decision.player == seat)?;
        self.in_ahead_round().then_some(found)
    }

    /// Whether `seat` passed ahead of its turn.
    pub(super) fn passed_ahead(&self, seat: PlayerId) -> bool {
        self.ahead_of(seat)
            .filter(|p| !p.hidden)
            .and_then(|p| p.given.as_ref())
            .is_some_and(|(answer, _)| *answer == pace::pass())
    }

    /// Whether the seat of `decision`, for which the rules say `verdict`, is passed for the moment it holds priority: it
    /// passed ahead, or cannot act and its dwell is over. The two look alike from every other seat. One that is away is
    /// waited for on its clock, unless that was so before it went.
    pub(super) fn is_ready(&self, decision: &Decision, verdict: Verdict) -> bool {
        let seat = decision.player;
        pace::is_priority(decision)
            && match verdict {
                Verdict::Ask => self.passed_ahead(seat),
                Verdict::Dwell => self.ahead_of(seat).filter(|p| p.hidden).is_some_and(|p| {
                    p.given.is_some()
                        || (!self.is_waited_for(decision)
                            && p.due.is_some_and(|due| due <= Instant::now()))
                }),
                Verdict::Pass => false,
            }
    }

    /// Takes what `seat` was asked, or waits at, out of the questions asked ahead, now that it holds priority.
    pub(super) fn take_ahead(&mut self, seat: PlayerId) -> Option<Pending> {
        if !self.in_ahead_round() {
            return None;
        }
        let at = self.ahead.iter().position(|p| p.decision.player == seat)?;
        Some(self.ahead.swap_remove(at))
    }

    /// Puts the questions of teammates who tried a play beside the holder ([`hold`](Running::hold)) back among those
    /// asked ahead.
    pub(super) fn rejoin_ahead(&mut self) {
        if !self.pace.dwell.is_off() {
            // The questions of the opening are nobody's priority and stay.
            let beside = self.side.extract_if(.., |p| pace::is_priority(&p.decision));
            self.ahead.extend(beside);
        }
    }

    /// The seats asked, or waiting, while the holder has not passed: the teammates who share its priority, then the seats
    /// after them once the round's first seat has passed. None while the dwell is off.
    fn seats_side_by_side(&self) -> Vec<PlayerId> {
        if self.pace.dwell.is_off() {
            return Vec::new();
        }
        let mut seats = self.engine.seats_beside();
        for seat in self.engine.seats_ahead() {
            if !seats.contains(&seat) {
                seats.push(seat);
            }
        }
        seats
    }

    /// Makes `ahead`, asked before its seat held priority, the pending decision, whose clock starts now. Its seat is
    /// sent it again only with a clock, under the same id.
    pub(super) fn reach(&mut self, ahead: Pending, decision: &Decision) -> Option<Issued> {
        let clock = self.clock_of(decision);
        let now = Instant::now();
        let delay = clock
            .map(|span| self.pace.shown_after(span))
            .filter(|delay| !delay.is_zero());
        let answered = ahead.given.is_some();
        let id = ahead.id;
        self.pending = Some(Pending {
            decision: decision.clone(),
            due: clock.and_then(|span| now.checked_add(span)),
            shown_at: delay.and_then(|delay| now.checked_add(delay)),
            ..ahead
        });
        let clock = clock.filter(|_| !answered);
        clock.map(|span| Issued {
            id,
            decision: decision.clone(),
            deadline_ms: Some(millis(span)),
            show_after_ms: delay.map(millis),
        })
    }

    /// Aligns the questions asked ahead with the game, after [`settle`](Running::settle) and
    /// [`settle_team`](Running::settle_team) or when `stops` or `yields` changed. While nothing but passes happened they
    /// stay, answers and waits included; any other step begins another round, in which every seat is asked and waits
    /// anew. With `keep_unchanged` a question the step left as it was stays too.
    pub(crate) fn settle_ahead(
        &mut self,
        keep_unchanged: bool,
        stops: &Stops,
        yields: &Yields,
    ) -> AheadNews {
        let round = self.engine.round_began();
        let same = round == self.ahead_round;
        let mut was = std::mem::take(&mut self.ahead);
        self.ahead_round = round;
        let mut news = AheadNews::default();
        for seat in self.seats_side_by_side() {
            let at = was.iter().position(|p| p.decision.player == seat);
            let kept = at.map(|at| was.swap_remove(at));
            let known = kept.as_ref().filter(|_| same).map(|p| p.decision.clone());
            let Some(decision) = known.or_else(|| self.engine.decision_ahead(seat)) else {
                was.extend(kept);
                continue;
            };
            let (verdict, _) = self.rules(&decision, stops, &mut yields.clone());
            let hidden = verdict == Verdict::Dwell;
            let stays = |p: &Pending| {
                (same || (keep_unchanged && p.decision == decision))
                    && p.hidden == hidden
                    && verdict != Verdict::Pass
            };
            match kept {
                Some(kept) if stays(&kept) => {
                    self.ahead.push(kept);
                    continue;
                }
                kept => was.extend(kept),
            }
            if verdict == Verdict::Pass {
                continue;
            }
            // Drawn for a seat that is asked too, so no draw tells what the seat could do.
            let wait = self.waits.wait(seat);
            let now = Instant::now();
            self.last_id += 1;
            let id = DecisionId(self.last_id);
            if !hidden {
                news.issued.push(Issued {
                    id,
                    decision: decision.clone(),
                    deadline_ms: None,
                    show_after_ms: None,
                });
            }
            self.ahead.push(Pending {
                id,
                decision,
                asked: now,
                due: hidden.then(|| now.checked_add(wait).unwrap_or(now)),
                shown_at: None,
                hidden,
                given: None,
            });
        }
        news.withdrawn = was.iter().filter_map(withdrawal).collect();
        news
    }

    /// Whether `seat` was asked ahead of its turn and has not answered.
    pub(crate) fn is_asked_ahead(&self, seat: PlayerId) -> bool {
        self.ahead_of(seat)
            .is_some_and(|p| !p.hidden && p.given.is_none())
    }

    /// Holds `answer`, `seat`'s to the decision `id`, until it has priority; `None` when that decision was not asked
    /// ahead, so the answer is one to give now. So is a play of a teammate who shares the holder's priority
    /// (CR 805.5): it is no secret, while their pass is held like any other and comes in turn.
    pub(crate) fn hold(
        &mut self,
        seat: PlayerId,
        id: DecisionId,
        answer: &Answer,
    ) -> Option<Result<(), Rejection>> {
        self.rejoin_ahead();
        let at = self.ahead.iter().position(|p| p.id == id && !p.hidden)?;
        let ahead = &mut self.ahead[at];
        if ahead.decision.player != seat || ahead.given.is_some() {
            return Some(Err(Rejection::stale()));
        }
        if !matches!(answer, Answer::Priority(_)) {
            let reason = "that is no answer to a question at priority";
            return Some(Err(Rejection::new(ErrorCode::IllegalAnswer, reason)));
        }
        if *answer != pace::pass() && self.engine.seats_beside().contains(&seat) {
            let beside = self.ahead.swap_remove(at);
            self.side.push(beside);
            return None;
        }
        ahead.given = Some((answer.clone(), Instant::now()));
        Some(Ok(()))
    }

    /// Whether a seat that answered ahead with a play holds priority now ([`take_held`](Running::take_held)).
    pub(crate) fn has_held(&self) -> bool {
        self.all().any(|p| p.given.is_some())
    }

    /// The answer given ahead by a seat that holds priority now, to be made; its question is open again until then.
    pub(crate) fn take_held(&mut self) -> Option<Held> {
        let mut open = self.pending.iter_mut().chain(&mut self.side);
        let pending = open.find(|p| p.given.is_some())?;
        let (answer, at) = pending.given.take()?;
        Some(Held {
            seat: pending.decision.player,
            id: pending.id,
            answer,
            at,
        })
    }

    /// A copy of the game for `seat` to search: as it is, or as it will be once the seats before it passed when the seat
    /// was asked ahead.
    pub(crate) fn table_of(&self, seat: PlayerId) -> Engine {
        let ahead = self.is_asked_ahead(seat);
        ahead
            .then(|| self.engine.handed_to(seat))
            .flatten()
            .unwrap_or_else(|| self.engine.clone())
    }

    /// The passes given ahead that the last run of passes made, each with where it begins in the log.
    pub(crate) fn passes_made(&mut self) -> Vec<(PlayerId, u64)> {
        std::mem::take(&mut self.made)
    }
}
