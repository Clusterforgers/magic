//! A started game as a plain state machine: the engine plus the decision ids that tell stale answers from current ones.

use std::collections::VecDeque;
use std::time::Duration;

use mtg_core::ids::PlayerId;
use mtg_engine::decision::Refusal;
use mtg_engine::error::IllegalAnswer;
use mtg_engine::forecast::CombatForecast;
use mtg_engine::manual::ManualAction;
use mtg_engine::stack_forecast::ForecastChange;
use mtg_engine::state::Stage;
use mtg_engine::{Answer, Checkpoint, Decision, Engine, EngineError, Event, GameState, replay};
use mtg_protocol::{
    DecidingView, DecisionId, ErrorCode, FullControlMode, LogWindow, ProtocolError, SNAPSHOT_LOG,
    ServerMessage, StateView, TableView, Viewer, project_window, spectator_viewer,
};
use tokio::time::Instant;

use crate::auto_skips;
use crate::auto_yields;
use crate::bank::Banks;
use crate::dwell::Waits;
use crate::idle_stops;
use crate::pace::{self, Pace, chosen_answer};
use crate::stack_stops;
use crate::stops::{self, Stops};
use crate::turn_time::TurnTimes;
use crate::windows::{self, Verdict};
use crate::yields::Yields;

/// Most priority passes made for idle seats in one go; past it the decision is sent as it is.
///
/// A real game needs a handful. The cap keeps one batch small and the actor responsive if a table
/// ever offers nothing to do for dozens of turns.
const MAX_IDLE_PASSES: usize = 500;

/// A client message that was refused, as the `Error` it becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rejection {
    pub(crate) code: ErrorCode,
    pub(crate) message: String,
    /// Which play the engine refused and why, for an illegal answer that names one.
    pub(crate) refusal: Option<Box<Refusal>>,
}

/// What the seat is told whose answer sets off more events than one may ([`mtg_engine::bound::MAX_EVENTS_AT_ONCE`]).
const TOO_MUCH: &str = "That move sets off more than the table can hold at once, so it was taken back. Try something else.";

impl Rejection {
    pub(crate) fn new(code: ErrorCode, message: impl Into<String>) -> Rejection {
        Rejection {
            code,
            message: message.into(),
            refusal: None,
        }
    }

    /// The rejection of an answer the engine found illegal, with the refused play when the engine names one.
    pub(crate) fn illegal(illegal: IllegalAnswer) -> Rejection {
        let message = illegal.to_string();
        Rejection {
            code: ErrorCode::IllegalAnswer,
            message,
            refusal: match illegal {
                IllegalAnswer::Refused(refusal) => Some(refusal),
                _ => None,
            },
        }
    }

    pub(crate) fn into_message(self) -> ServerMessage {
        ServerMessage::Error {
            code: self.code,
            message: self.message,
            refusal: self.refusal.map(|refusal| *refusal),
        }
    }

    fn engine_failed() -> Rejection {
        Rejection::new(
            ErrorCode::Internal,
            "the game engine failed; the game is unchanged",
        )
    }

    fn stale() -> Rejection {
        Rejection::new(
            ErrorCode::StaleDecision,
            "that decision is not pending for you",
        )
    }
}

/// One engine step taken in memory but not yet persisted or announced.
#[derive(Debug)]
pub(crate) struct Step {
    /// The state before the step, which event projection needs.
    pub(crate) before: GameState,
    /// Undoes the step if it cannot be persisted.
    pub(crate) checkpoint: Checkpoint,
    /// Who was asked how to attack before the step.
    pub(crate) attacker: Option<PlayerId>,
    /// The events the step produced.
    pub(crate) events: Vec<Event>,
    /// Log position of the first event.
    pub(crate) from_seq: u64,
    /// The seat whose message caused the step.
    pub(crate) origin: PlayerId,
    /// Whether a pending decision the step left unchanged keeps its id.
    pub(crate) keep_unchanged: bool,
    /// Whether the step is the origin seat's pass of priority (its own, or the table's at its clock or dwell).
    pub(crate) passed: bool,
    /// The banks before the step, which come back if it cannot be persisted.
    pub(crate) banks: Banks,
    /// The turn times before the step, which come back with the banks.
    pub(crate) times: TurnTimes,
    /// Whether the step cut the log back to `from_seq` (a take-back, or a cast backed out of with its mana): the store is
    /// cut there and every viewer gets a snapshot instead of a batch.
    pub(crate) cut: bool,
}

/// The decision awaiting an answer, the id the client must echo and when its clock runs out.
#[derive(Debug, Clone)]
struct Pending {
    id: DecisionId,
    decision: Decision,
    /// When its seat was first asked; a change by hand of the same question keeps it.
    asked: Instant,
    /// When the server answers for the seat; `None` for a decision without a clock.
    due: Option<Instant>,
    /// When the countdown shows; `None` for a decision without a clock or one that shows at once.
    shown_at: Option<Instant>,
    /// Whether the decision is held back for the seat's dwell: never sent, and the table passes for the seat at `due`.
    hidden: bool,
    /// What the seat answered before it held priority, and when (`ahead.rs`).
    given: Option<(Answer, Instant)>,
}

/// A decision just issued: what its seat is sent.
#[derive(Debug)]
pub(crate) struct Issued {
    pub(crate) id: DecisionId,
    pub(crate) decision: Decision,
    /// Milliseconds on its clock, if it has one.
    pub(crate) deadline_ms: Option<u64>,
    /// Milliseconds before the countdown shows, if it does not show at once.
    pub(crate) show_after_ms: Option<u64>,
}

/// A clock extended by an extension of its seat's bank.
#[derive(Debug)]
pub(crate) struct Extended {
    pub(crate) id: DecisionId,
    pub(crate) decision: Decision,
    /// Milliseconds the seat now has.
    pub(crate) deadline_ms: u64,
    /// Extensions the seat has left.
    pub(crate) bank: u8,
}

/// Where a run of passes stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Halt {
    /// At a decision that its seat is sent, at one that is cut short, or at the end of the game.
    Ask,
    /// At a priority window of a seat that cannot act: the table passes for it once its dwell is over.
    Dwell,
}

/// A started game.
#[derive(Debug)]
pub(crate) struct Running {
    pub(crate) engine: Engine,
    pending: Option<Pending>,
    /// The decisions asked together with the engine's own, each with its own id: the other seats' in the opening, the
    /// teammates' priority beside the holder's under shared team turns (`team.rs`).
    side: Vec<Pending>,
    /// The seats still to receive priority in this round, asked or waiting ahead of their turn (`ahead.rs`).
    ahead: Vec<Pending>,
    /// Where in the log the round of `ahead` began ([`Engine::round_began`]).
    ahead_round: usize,
    /// The passes given ahead that the last run of passes made: the seat and where each begins in the log.
    made: Vec<(PlayerId, u64)>,
    last_id: u64,
    pace: Pace,
    /// The dwells of the idle windows, drawn apart from the game.
    waits: Waits,
    /// The extensions each seat holds; empty again when a game is resumed.
    banks: Banks,
    /// The time each seat has used on its own turns; from zero again when a game is resumed.
    times: TurnTimes,
    /// Whether the table played with manual cards when the game began.
    manual_play: bool,
    /// Manual actions that came while a replacement question held a batch, applied in order once it is answered.
    deferred: VecDeque<(PlayerId, ManualAction)>,
    /// Set by a manual step: the next settle keeps the clock of a decision of the same seat and kind.
    clock_kept: bool,
    /// After a step back in an announcement: the most answers a question of it came after before (`stepped_clock`).
    stepped: Option<usize>,
    /// The seats the table was last told it waits for (`ServerMessage::Deciding`).
    told_deciding: Vec<DecidingView>,
    /// Which seats have a client, as the table last looked (`away.rs`).
    here: Vec<away::Here>,
    /// The wait for a seat that is away the table was last told of.
    told_wait: Option<DecisionId>,
    /// The seats that were last told their pass is held (`ahead.rs`).
    told_held: Vec<bool>,
    /// The seats whose deck list is public whatever the house rules say: an unchanged precon.
    public_lists: Vec<PlayerId>,
    /// The answers seats gave for groups of equal triggers (`same.rs`).
    same: Vec<same::SameAnswer>,
}

pub(crate) fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

/// Whole milliseconds, saturating.
fn millis(span: Duration) -> u64 {
    u64::try_from(span.as_millis()).unwrap_or(u64::MAX)
}

/// The seats the engine waits on now: the player of its pending decision.
fn asked(engine: &Engine) -> Vec<PlayerId> {
    engine
        .decision()
        .map(|decision| decision.player)
        .into_iter()
        .collect()
}

mod ahead;
mod away;
mod manual;
mod opening;
mod resting;
mod same;
mod team;

#[cfg(test)]
mod interruptions;
#[cfg(test)]
mod pass_reads;

pub(crate) use ahead::{AheadNews, Withdrawn};

impl Running {
    /// Wraps `engine`; call [`settle`](Running::settle) to issue the first decision id.
    pub(crate) fn new(mut engine: Engine, pace: Pace) -> Running {
        engine.set_rewind_on_cancel(true);
        engine.set_fail_soft(true);
        let clocks = pace.clocks(engine.state().ruleset().timers());
        let mut banks = Banks::new(engine.state().players().len(), clocks.extension.is_some());
        banks.watch(engine.state());
        let mut times = TurnTimes::new(engine.state().players().len());
        times.watch(engine.state(), &asked(&engine), Instant::now());
        let here = vec![away::Here::default(); engine.state().players().len()];
        Running {
            here,
            told_wait: None,
            told_held: vec![false; engine.state().players().len()],
            engine,
            pending: None,
            side: Vec::new(),
            ahead: Vec::new(),
            ahead_round: 0,
            made: Vec::new(),
            last_id: 0,
            pace,
            waits: Waits::fresh(pace.dwell),
            banks,
            times,
            manual_play: false,
            deferred: VecDeque::new(),
            clock_kept: false,
            stepped: None,
            same: Vec::new(),
            told_deciding: Vec::new(),
            public_lists: Vec::new(),
        }
    }

    /// This game rebuilt as `engine` from the stored log (`GameActor::reload`): the pace, the table's flags, the banks
    /// and the turn times stay, and the decision ids go on from the last one issued, so no answer to this game fits
    /// that one. Call [`settle`](Running::settle) to issue its decisions.
    pub(crate) fn reloaded(&self, engine: Engine) -> Running {
        let mut running = Running::new(engine, self.pace)
            .with_manual_play(self.manual_play)
            .with_public_lists(self.public_lists.clone());
        running.last_id = self.last_id;
        running.banks = self.banks.rewound(running.engine.state());
        running.times = self.times.clone();
        running.watch_times();
        running.told_deciding.clone_from(&self.told_deciding);
        running.here.clone_from(&self.here);
        running.told_held.clone_from(&self.told_held);
        running
    }

    /// The game whose `seats` play a deck whose list is public (an unchanged precon).
    pub(crate) fn with_public_lists(mut self, seats: Vec<PlayerId>) -> Running {
        self.public_lists = seats;
        self
    }

    /// The game of a table that plays with manual cards (`on`) or not.
    #[must_use]
    pub(crate) fn with_manual_play(mut self, on: bool) -> Running {
        self.manual_play = on;
        self
    }

    /// Whether the table played with manual cards when the game began.
    pub(crate) fn manual_play(&self) -> bool {
        self.manual_play
    }

    /// Writes the extensions every seat holds and the time it has used on its own turns into `table`.
    pub(crate) fn stamp(&self, table: &mut TableView) {
        self.banks.stamp(table);
        self.times.stamp(table, Instant::now());
    }

    /// Takes back the banks and turn times a step changed, once the step is undone.
    pub(crate) fn restore_banks(&mut self, banks: Banks, times: TurnTimes) {
        self.banks = banks;
        self.times = times;
    }

    /// The seat whose turn `seat` plays on: itself on its own turn or its team's shared turn (CR 805.3), else the
    /// active player; `None` once the active player has left.
    fn turn_of(&self, seat: PlayerId) -> Option<PlayerId> {
        let state = self.engine.state();
        state
            .active_player()
            .map(|active| if state.is_active(seat) { seat } else { active })
    }

    /// Charges the turn time to the seats the engine waits on now.
    fn watch_times(&mut self) {
        let waiting = asked(&self.engine);
        self.times
            .watch(self.engine.state(), &waiting, Instant::now());
    }

    /// Stops the turn count while no seat is connected (`paused`) and restarts it when one is.
    pub(crate) fn pause_turn_time(&mut self, paused: bool) {
        self.times.pause(paused, Instant::now());
    }

    /// The pending decision's clock has run out and the table answers for its seat: the seat used a clock.
    pub(crate) fn clock_ran_out(&mut self) {
        let seat = self.expiring().map(|p| p.decision.player);
        if let Some(seat) = seat {
            self.banks.ran_out(seat, self.turn_of(seat));
            self.misses(seat);
        }
    }

    /// Gives the pending decision's clock one more extension if its seat holds one.
    ///
    /// Only a decision that was sent is extended (a decision held back for a dwell never is): the deadline
    /// moves by the extension's length and the countdown shows at once. Priority of a seat that is away is not extended:
    /// nobody is there to use it. `None` when there is nothing to extend, so the table answers for the seat.
    pub(crate) fn extend(&mut self) -> Option<Extended> {
        let length = self
            .pace
            .clocks(self.engine.state().ruleset().timers())
            .extension?;
        let (seat, due, waits) = self.expiring().map(|p| {
            let waits = p.hidden || self.is_waited_for(&p.decision);
            (p.decision.player, p.due, waits)
        })?;
        let due = due?;
        if waits || !self.banks.spend(seat) {
            return None;
        }
        self.banks.ran_out(seat, self.turn_of(seat));
        let now = Instant::now();
        let from = due.max(now);
        let new_due = from.checked_add(length).unwrap_or(from);
        let bank = self.banks.held(seat);
        let pending = self.expiring_mut()?;
        pending.due = Some(new_due);
        pending.shown_at = None;
        Some(Extended {
            id: pending.id,
            decision: pending.decision.clone(),
            deadline_ms: millis(new_due.saturating_duration_since(now)),
            bank,
        })
    }

    /// The seat that must answer, if any.
    pub(crate) fn waiting_on(&self) -> Option<PlayerId> {
        self.pending.as_ref().map(|p| p.decision.player)
    }

    /// When the pending decision's clock runs out, if it has one.
    pub(crate) fn due(&self) -> Option<Instant> {
        self.expiring().and_then(|p| p.due)
    }

    /// The seat and kind of the pending decision when it was sent, or its seat is away and waited for all the same (so
    /// its clock is a response clock, not a dwell).
    pub(crate) fn sent_decision(&self) -> Option<(PlayerId, &'static str)> {
        let pending = self.expiring().filter(|p| self.on_clock(p))?;
        Some((pending.decision.player, pending.decision.kind.name()))
    }

    /// Moves the clock of the pending decision to `due` (nothing happens for a decision without one).
    pub(crate) fn postpone(&mut self, due: Instant) {
        if let Some(pending) = self.expiring_mut().filter(|p| p.due.is_some()) {
            pending.due = Some(due);
        }
    }

    /// Drops the clock of the pending decision, so a decision the server cannot answer for is not retried forever.
    pub(crate) fn stop_clock(&mut self) {
        if let Some(pending) = self.expiring_mut() {
            pending.due = None;
        }
    }

    /// What the table does with `decision` under `stops` and `yields`: with the dwell switched off, a pass after a
    /// dwell is a pass at once.
    fn verdict(&self, decision: &Decision, stops: &Stops, yields: &mut Yields) -> Verdict {
        self.judge(decision, stops, yields).0
    }

    /// [`rules`](Running::rules) for a seat that holds priority now: one that passed ahead of its turn, or whose dwell
    /// ran beside the seats before it and is over, is passed for at once, the same in both cases (`ahead.rs`).
    fn judge(
        &self,
        decision: &Decision,
        stops: &Stops,
        yields: &mut Yields,
    ) -> (Verdict, Option<Answer>) {
        match self.rules(decision, stops, yields) {
            (verdict, None) if self.is_ready(decision, verdict) => (Verdict::Pass, None),
            judged => judged,
        }
    }

    /// [`verdict`](Running::verdict) with the answer the table gives when it passes, if it is not a plain pass: worked
    /// out once for the verdict and the pass.
    fn rules(
        &self,
        decision: &Decision,
        stops: &Stops,
        yields: &mut Yields,
    ) -> (Verdict, Option<Answer>) {
        if let Some(answer) = self.auto_answer(decision, stops) {
            return (Verdict::Pass, Some(answer));
        }
        if self.pays_settled(decision, stops) {
            let verdict = if self.pace.dwell.is_off() {
                Verdict::Pass
            } else {
                Verdict::Dwell
            };
            return (verdict, Some(proposed()));
        }
        // A yield to the ability on top passes at once, whatever the seat holds: the pace shows the choice alone.
        if auto_yields::passes_for(decision, stops, self.engine.state())
            || stack_stops::passes_for(decision, stops, self.engine.state())
            || self.same_passes(decision)
        {
            return (Verdict::Pass, None);
        }
        let verdict = match windows::verdict(decision, stops, yields, self.engine.state()) {
            Verdict::Dwell if self.pace.dwell.is_off() => Verdict::Pass,
            Verdict::Ask if self.is_missed(decision) => Verdict::Dwell,
            Verdict::Pass if self.tells_by_passing(decision, yields) => Verdict::Dwell,
            other => other,
        };
        (verdict, None)
    }

    /// Pays a cost of nothing, which asks the player for nothing: at the first question of a cast or activation, or
    /// after the press on one target, one way or its optional costs. After several picks (cards for a cost, modes, a
    /// number, targets) the payment is the one question that says the announcement ends, so it is asked.
    fn pays_nothing(&self, decision: &Decision) -> Option<Answer> {
        use mtg_engine::StepChoice;
        let mtg_engine::DecisionKind::PayMana(options) = &decision.kind else {
            return None;
        };
        let pressed = match self
            .engine
            .announced_steps(decision.player)
            .pop()
            .map(|step| step.chose)
        {
            None | Some(StepChoice::Option(_) | StepChoice::Costs(_)) => true,
            Some(StepChoice::Targets(targets)) => targets.len() <= 1,
            Some(_) => false,
        };
        (pressed && options.cost.is_generic_only(0) && !options.attack && !options.block)
            .then_some(Answer::PayMana(mtg_engine::decision::PayChoice::Auto))
    }

    /// Pays for an announced spell or ability at once when it can be paid for in one way only
    /// ([`mtg_engine::Engine::pays_one_way`]) or when one payment leaves all that any other would
    /// ([`mtg_engine::Engine::best_payment`]), unless the seat wants to see every payment
    /// ([`AutoChoices::show_payment`]).
    fn pays_without_loss(&self, decision: &Decision, stops: &Stops) -> Option<Answer> {
        use mtg_engine::decision::PayChoice;
        let pays = matches!(decision.kind, mtg_engine::DecisionKind::PayMana(_));
        if !pays || stops.auto_choices(decision.player).show_payment {
            return None;
        }
        if self.engine.pays_one_way() {
            return Some(Answer::PayMana(PayChoice::Auto));
        }
        let best = self.engine.best_payment()?;
        Some(Answer::PayMana(PayChoice::Manual(best)))
    }

    /// Whether the seat lets the table make the payment asked, since no other leaves it more of what it holds
    /// ([`AutoChoices::pay_settled`]). Unlike [`pays_without_loss`](Self::pays_without_loss) this reads the hand, so the
    /// table waits a dwell first: a payment made at once would tell the others that the seat holds nothing for the mana.
    fn pays_settled(&self, decision: &Decision, stops: &Stops) -> bool {
        let seat = decision.player;
        let choices = stops.auto_choices(seat);
        choices.pay_settled
            && !choices.show_payment
            && stops.full_control(seat) == FullControlMode::Off
            && matches!(decision.kind, mtg_engine::DecisionKind::PayMana(_))
            && self.engine.payment_stakes().is_some_and(|at| at.settled)
    }

    /// The answer the table gives for `decision` when its seat is out of Full Control, which asks every question: the
    /// engine's when the rules leave one ([`mtg_engine::choose::sole_answer`]), else the payment of nothing
    /// ([`pays_nothing`](Self::pays_nothing)) and the payment that gives nothing up
    /// ([`pays_without_loss`](Self::pays_without_loss)), else the seat's rule for its own triggers
    /// ([`auto_skips`]), else the plain answer of a kind the seat
    /// lets the server answer ([`AutoChoices`]).
    fn auto_answer(&self, decision: &Decision, stops: &Stops) -> Option<Answer> {
        // The seat asked for it with the question before it, whatever it plays by hand.
        if let Some(answer) = self.same_answer(decision) {
            return Some(answer);
        }
        let off = stops.full_control(decision.player) == FullControlMode::Off;
        if !off || pace::is_priority(decision) {
            return None;
        }
        let state = self.engine.state();
        mtg_engine::choose::sole_answer(state, decision)
            .or_else(|| self.pays_nothing(decision))
            .or_else(|| self.pays_without_loss(decision, stops))
            .or_else(|| auto_skips::answer(decision, stops, state))
            .or_else(|| chosen_answer(decision, stops.auto_choices(decision.player)))
    }

    /// What the table does with the pending decision if it is `seat`'s, under `stops` and `yields`.
    ///
    /// Nothing is changed: a yield the decision would end stays in `yields`.
    pub(crate) fn verdict_pending(
        &self,
        seat: PlayerId,
        stops: &Stops,
        yields: &Yields,
    ) -> Option<Verdict> {
        let pending = self.pending.as_ref().filter(|p| p.decision.player == seat);
        pending.map(|p| self.verdict(&p.decision, stops, &mut yields.clone()))
    }

    /// Whether the pending decision is `seat`'s and the table does not ask it under `stops` and `yields`: it passes
    /// for the seat, at once or after a dwell.
    pub(crate) fn passes_pending(&self, seat: PlayerId, stops: &Stops, yields: &Yields) -> bool {
        self.verdict_pending(seat, stops, yields)
            .is_some_and(|verdict| verdict != Verdict::Ask)
    }

    /// Whether the pending decision is `seat`'s, is held back for its dwell and is one that `stops` and `yields`
    /// now ask the seat: its dwell is over and it has to be sent.
    pub(crate) fn dwell_ends(&self, seat: PlayerId, stops: &Stops, yields: &Yields) -> bool {
        let held = self
            .pending
            .as_ref()
            .is_some_and(|p| p.hidden && p.decision.player == seat);
        held && self.verdict_pending(seat, stops, yields) == Some(Verdict::Ask)
    }

    /// Aligns the pending decisions with the engine's and returns what clients must be sent: in the opening every seat's at once
    /// ([`settle_opening`](Running::settle_opening)), otherwise the one decision, if anything.
    ///
    /// Every new decision gets a fresh id and, when [`Pace`] gives it one, a clock that starts now. With
    /// `keep_unchanged`, a decision that did not change keeps its id and clock and is not sent again, so a
    /// concession elsewhere does not invalidate a pending answer.
    ///
    /// At `Halt::Dwell` the decision is held back instead of sent: it gets no clock but a dwell of its own
    /// ([`Waits::wait`], drawn now, whatever the windows before it were), and the actor passes for the seat at that
    /// time. A decision that is held back and unchanged keeps its wait.
    pub(crate) fn settle(&mut self, keep_unchanged: bool, halt: Halt) -> Vec<Issued> {
        if self.engine.state().stage() == Stage::Mulligan && halt == Halt::Ask {
            return self.settle_opening();
        }
        self.rejoin_ahead();
        // The teammates' decisions are settled after, with the stops (`settle_team`); a dwell asks none.
        if halt == Halt::Dwell {
            self.side.clear();
        }
        self.settle_one(keep_unchanged, halt).into_iter().collect()
    }

    /// [`settle`](Running::settle) outside the opening: the engine's one decision.
    fn settle_one(&mut self, keep_unchanged: bool, halt: Halt) -> Option<Issued> {
        let Some(decision) = self.engine.offered_decision() else {
            self.pending = None;
            return None;
        };
        let dwell = halt == Halt::Dwell;
        let carried = self.carried_clock(&decision, dwell);
        let kept = self
            .pending
            .as_ref()
            .is_some_and(|p| p.decision == decision && p.hidden == dwell);
        if keep_unchanged && kept {
            return None;
        }
        self.last_id += 1;
        let id = DecisionId(self.last_id);
        let priority = pace::is_priority(&decision);
        // A seat that was asked, or began to wait, ahead of its turn goes on with that question or that wait.
        let ahead = self.take_ahead(decision.player).filter(|_| priority);
        if let Some(ahead) = ahead.filter(|p| p.hidden == dwell) {
            if dwell {
                // The clock of a seat that is away starts as it holds priority, like that of a question.
                let due = self.wait_ends(&decision, ahead.due);
                self.pending = Some(Pending {
                    due,
                    given: None,
                    ..ahead
                });
                return None;
            }
            // Otherwise the seat is asked something else by now.
            if ahead.decision == decision || ahead.given.is_some() {
                return self.reach(ahead, &decision);
            }
        }
        // Drawn for a seat that is asked too, so no draw tells what the seat could do.
        let wait = if priority || dwell {
            self.waits.wait(decision.player)
        } else {
            Duration::ZERO
        };
        if dwell {
            let now = Instant::now();
            let due = self.wait_ends(&decision, Some(now.checked_add(wait).unwrap_or(now)));
            self.pending = Some(Pending {
                id,
                decision,
                asked: now,
                due,
                shown_at: None,
                hidden: true,
                given: None,
            });
            return None;
        }
        if let Some((due, shown_at)) = carried {
            return Some(self.reissue(id, decision, due, shown_at));
        }
        let clock = self.clock_of(&decision);
        let now = Instant::now();
        let due = clock.and_then(|span| now.checked_add(span));
        let delay = clock
            .map(|span| self.pace.shown_after(span))
            .filter(|delay| !delay.is_zero());
        self.pending = Some(Pending {
            id,
            decision: decision.clone(),
            asked: now,
            due,
            shown_at: delay.and_then(|delay| now.checked_add(delay)),
            hidden: false,
            given: None,
        });
        Some(Issued {
            id,
            decision,
            deadline_ms: clock.map(millis),
            show_after_ms: delay.map(millis),
        })
    }

    /// The length of the clock `decision` gets when it is issued, if it has one.
    fn clock_of(&self, decision: &Decision) -> Option<Duration> {
        let state = self.engine.state();
        if state.stage() == Stage::Mulligan {
            return Pace::OPENING_CLOCK;
        }
        // A Two-Headed Giant teammate of the active player plays on the turn's clock too (CR 805.3).
        let active = if state.is_active(decision.player) {
            decision.player
        } else {
            state.turn().active()
        };
        let rules = state.ruleset();
        self.pace
            .clock_for(decision, active, rules.blocker_timer(), rules.timers())
    }

    /// The latest events of the game (at most `SNAPSHOT_LOG`) as `seat` saw them, with the names of the objects they
    /// mention that the state no longer shows, rebuilt from the setup and the log; a failure leaves both empty, since the
    /// log is only a courtesy of the snapshot.
    fn recent_log(&self, seat: Viewer) -> LogWindow {
        let events = self.engine.events();
        let (ahead, window) = events.split_at(events.len().saturating_sub(SNAPSHOT_LOG));
        let rebuilt = replay(self.engine.setup(), ahead)
            .map_err(ProtocolError::from)
            .and_then(|before| project_window(&before, window, seat));
        rebuilt.unwrap_or_else(|error| {
            tracing::warn!(%error, "could not rebuild the log for a snapshot");
            LogWindow {
                log: Vec::new(),
                names: Vec::new(),
                hosts: Vec::new(),
            }
        })
    }

    /// Milliseconds before the table answers for `seat`: the time left on its decision that was sent, `None` when it has
    /// none on a clock. A decision held back for its dwell was never sent, so it has none here either, but for that of a
    /// seat that is away, which waits on the clock of a question.
    pub(crate) fn time_left(&self, seat: PlayerId) -> Option<u64> {
        let pending = self
            .all()
            .find(|p| p.decision.player == seat && self.on_clock(p))?;
        let due = pending.due?;
        Some(millis(due.saturating_duration_since(Instant::now())))
    }

    /// Who the game waits for now and what each decides: every pending decision, a held-back priority window and
    /// the teammates who share a priority too.
    pub(crate) fn deciding(&self) -> Vec<DecidingView> {
        if self.engine.result().is_some() {
            return Vec::new();
        }
        let told = |decision| DecidingView::told(&self.engine, decision);
        let holder = self.pending.as_ref().map(|p| &p.decision);
        if holder.is_some_and(pace::is_priority) {
            // The team that shares the priority, the same whether its other seats are asked beside the holder or not.
            let team = self.engine.decisions();
            return holder
                .into_iter()
                .chain(team.iter().skip(1))
                .map(told)
                .collect();
        }
        self.all().map(|p| told(&p.decision)).collect()
    }

    /// The list of [`deciding`](Running::deciding) when it changed since the table was last told, noting it as told.
    pub(crate) fn deciding_news(&mut self) -> Option<Vec<DecidingView>> {
        let now = self.deciding();
        if now == self.told_deciding {
            return None;
        }
        self.told_deciding.clone_from(&now);
        Some(now)
    }

    /// What a client needs to catch up: a snapshot, who the game waits for, its pending decision and the result if the game is over.
    ///
    /// The decision carries the time its clock has left, not the time it started with. One that is held back for its
    /// dwell is not sent: the seat is passed for, and a snapshot taken meanwhile must not tell it so.
    pub(crate) fn sync_messages(&self, viewer: impl Into<Viewer>) -> Vec<ServerMessage> {
        self.sync_after(viewer, false)
    }

    /// [`sync_messages`](Running::sync_messages), with the snapshot marked `rewound` when the log was cut back.
    pub(crate) fn sync_after(
        &self,
        viewer: impl Into<Viewer>,
        rewound: bool,
    ) -> Vec<ServerMessage> {
        let viewer = viewer.into();
        // A spectator beside a player is asked nothing and may not look through that player's deck.
        let seat = if viewer.is_spectator(self.engine.state()) {
            spectator_viewer(self.engine.state())
        } else {
            viewer.side()
        };
        let mut view = StateView::for_player(self.engine.state(), viewer);
        self.stamp(&mut view.table);
        let LogWindow { log, names, hosts } = self.recent_log(viewer);
        let mut messages = vec![
            ServerMessage::Snapshot {
                seq: count(self.engine.events().len()),
                state: Box::new(view),
                log,
                names,
                hosts,
                rewound,
            },
            ServerMessage::Deciding {
                seats: self.deciding(),
            },
        ];
        let visible = self
            .asked()
            .find(|p| p.decision.player == seat && p.given.is_none());
        if let Some(pending) = visible {
            let now = Instant::now();
            messages.push(ServerMessage::Decision {
                id: pending.id,
                decision: pending.decision.clone(),
                deadline_ms: pending
                    .due
                    .map(|due| millis(due.saturating_duration_since(now))),
                show_after_ms: pending
                    .shown_at
                    .map(|at| millis(at.saturating_duration_since(now)))
                    .filter(|ms| *ms > 0),
                asking: crate::asked::asking_view(&self.engine, &pending.decision),
            });
        }
        if let Some(result) = self.engine.result() {
            messages.push(ServerMessage::GameOver { result });
        } else {
            // Last, so the table and its question come first; a finished game needs no pictures ahead.
            messages.extend(self.deck_pictures(seat));
        }
        messages
    }

    /// The seats whose deck list every viewer may look through: every seat under the open-deck house rule, else each
    /// seat that plays an unchanged precon.
    pub(crate) fn public_lists(&self) -> Vec<PlayerId> {
        if self.engine.state().ruleset().open_decks() {
            return (0..self.engine.setup().players.len())
                .map(PlayerId::from_index)
                .collect();
        }
        self.public_lists.clone()
    }

    /// The pictures `seat` may load ahead and the lists it may look through ([`mtg_protocol::deck_pictures`],
    /// [`mtg_protocol::deck_lists`]); none when there is neither. A card without a picture is listed by its name.
    pub(crate) fn deck_pictures(&self, seat: PlayerId) -> Option<ServerMessage> {
        let public = self.public_lists();
        let setup = self.engine.setup();
        let cards = mtg_protocol::deck_pictures(setup, seat, &public);
        let decks = mtg_protocol::deck_lists(setup, seat, &public);
        (!(cards.is_empty() && decks.is_empty()))
            .then_some(ServerMessage::DeckPictures { cards, decks })
    }

    /// Applies `seat`'s answer to the decision `id`, if that decision is pending for that seat.
    ///
    /// A decision held back for its dwell was never sent, so no client is answering it: that is stale too.
    pub(crate) fn answer(
        &mut self,
        seat: PlayerId,
        id: DecisionId,
        answer: Answer,
    ) -> Result<Step, Rejection> {
        if self.all().find(|p| p.id == id).is_none_or(|p| p.hidden) {
            return Err(Rejection::stale());
        }
        self.apply_answer(seat, id, answer, Engine::apply_for)
    }

    /// The kind of the decision `id` that `seat` was sent and has not answered, and when it was asked.
    pub(crate) fn asked_at(
        &self,
        seat: PlayerId,
        id: DecisionId,
    ) -> Option<(&'static str, Instant)> {
        self.asked()
            .find(|p| p.id == id && p.decision.player == seat && p.given.is_none())
            .map(|p| (p.decision.kind.name(), p.asked))
    }

    /// The decision `seat` was sent and has not answered.
    pub(crate) fn sent_to(&self, seat: PlayerId) -> Option<DecisionId> {
        self.asked()
            .find(|p| p.decision.player == seat && p.given.is_none())
            .map(|p| p.id)
    }

    /// Whether the decision `id` is the pending one and is `seat`'s.
    fn is_pending_for(&self, seat: PlayerId, id: DecisionId) -> bool {
        self.all().any(|p| p.id == id && p.decision.player == seat)
    }

    /// [`answer`](Running::answer) for the pending decision whether or not a client was sent it.
    fn apply_answer(
        &mut self,
        seat: PlayerId,
        id: DecisionId,
        answer: Answer,
        apply: fn(&mut Engine, PlayerId, Answer) -> Result<Vec<Event>, EngineError>,
    ) -> Result<Step, Rejection> {
        if !self.is_pending_for(seat, id) {
            return Err(Rejection::stale());
        }
        let passes = answer == pace::pass();
        // A teammate's answer beside the holder leaves the holder's decision, its id and its clock as they were.
        let beside = self.is_team_side(id);
        let from = self.engine.answers_taken();
        let back = from.filter(|_| matches!(answer, Answer::Back(_)));
        self.step(seat, beside, |engine| apply(engine, seat, answer))
            .map(|step| {
                if let Some(answers) = back {
                    self.stepped_back(answers);
                }
                Step {
                    passed: passes,
                    ..step
                }
            })
            .map_err(|error| match error {
                EngineError::Illegal(illegal) => Rejection::illegal(illegal),
                EngineError::NoDecision => {
                    Rejection::new(ErrorCode::StaleDecision, "no decision is pending")
                }
                EngineError::TooLong(events) => {
                    tracing::warn!(seat = seat.index(), events, "an answer set off too much");
                    Rejection::new(ErrorCode::Unfinished, TOO_MUCH)
                }
                other => {
                    tracing::warn!(seat = seat.index(), error = %other, "the engine failed on an answer");
                    Rejection::engine_failed()
                }
            })
    }

    /// The forecast of `answer` to the decision `id`, only if that decision is pending for `seat` right now and the
    /// engine can preview the answer: the combat forecast of an attack or block, the stack forecast of a spell's targets;
    /// nothing is logged and the engine is not changed.
    pub(crate) fn preview(
        &self,
        seat: PlayerId,
        id: DecisionId,
        answer: &Answer,
    ) -> (Option<CombatForecast>, Vec<ForecastChange>) {
        let current = self
            .pending
            .as_ref()
            .is_some_and(|p| p.id == id && p.decision.player == seat && !p.hidden);
        if !current {
            return (None, Vec::new());
        }
        if matches!(answer, Answer::ChooseTargets(_)) {
            return (
                None,
                self.engine
                    .preview_targets(seat, answer)
                    .unwrap_or_default(),
            );
        }
        (self.engine.preview_forecast(seat, answer).ok(), Vec::new())
    }

    /// Answers the pending decision for its seat with the safe default: a pass, or no blocks.
    ///
    /// It goes through the same checks, log and projection as [`answer`](Running::answer), so it is handled like the
    /// seat's own move, whether the decision was sent to the seat or held back for its dwell.
    pub(crate) fn fall_back(&mut self) -> Result<Step, Rejection> {
        let pending = self.expiring();
        let Some((id, seat, answer)) = pending.and_then(|p| {
            // A payment is held back only where the table makes it: it goes on, where a clock that ran out takes it back.
            let pays = p.hidden && matches!(p.decision.kind, mtg_engine::DecisionKind::PayMana(_));
            let answer = if pays {
                Some(proposed())
            } else {
                pace::fallback(&p.decision)
            };
            answer.map(|answer| (p.id, p.decision.player, answer))
        }) else {
            return Err(Rejection::new(
                ErrorCode::StaleDecision,
                "no decision is pending that can be answered for its seat",
            ));
        };
        // The questions asked as one share the one clock, so each gets the same answer now.
        let answer = match self.engine.as_one() {
            Some(asked)
                if asked.times > 1 && self.engine.decision().is_some_and(|d| d.player == seat) =>
            {
                let answers = usize::try_from(asked.times).unwrap_or(1);
                Answer::AsOne(vec![answer; answers])
            }
            _ => answer,
        };
        self.apply_answer(seat, id, answer, Engine::apply_late)
    }

    /// Passes for every seat the windows pass for at once ([`windows::verdict`]: not in Full Control, not at a window
    /// of its own, or yielding, or at a window that is not one of the default table) until some decision needs a
    /// player or the pass has to wait, and gives the engine's answer to a question that leaves one for a seat out of
    /// Full Control.
    ///
    /// The passes go through the engine like any answer; their events are added to `events`, so the
    /// whole stretch is saved and shown as one batch. A seat that is asked, or is asked anything else, stops the
    /// run, and so does the end of the game; so does a seat that must wait at its window (`Window::dwells`) while the
    /// dwell is on, with `Halt::Dwell`: nothing is passed for it here, the actor does that when its dwell is over. A yield
    /// that reaches its end on the way is dropped from `yields`, and the one-turn stops of the steps the passes
    /// leave are cleared from `stops`; the caller keeps both only if the stretch is saved.
    pub(crate) fn skip_idle(
        &mut self,
        events: &mut Vec<Event>,
        stops: &mut Stops,
        yields: &mut Yields,
    ) -> Halt {
        self.made.clear();
        self.skip_up_to(MAX_IDLE_PASSES, events, stops, yields)
    }

    /// [`skip_idle`](Running::skip_idle) with a limit on the passes, which a test can make small.
    fn skip_up_to(
        &mut self,
        limit: usize,
        events: &mut Vec<Event>,
        stops: &mut Stops,
        yields: &mut Yields,
    ) -> Halt {
        for _ in 0..limit {
            let Some(decision) = self.engine.decision() else {
                return Halt::Ask;
            };
            let (verdict, answer) = self.judge(decision, stops, yields);
            match verdict {
                Verdict::Ask => return Halt::Ask,
                Verdict::Dwell => return Halt::Dwell,
                Verdict::Pass => {}
            }
            let answer = answer.unwrap_or_else(pace::pass);
            let at = stops::place(self.engine.state());
            let on_stack = stops::by_hand_on_stack(self.engine.state());
            let seat = decision.player;
            let attack = idle_stops::asked_to_attack(Some(decision)).is_some();
            let own = self.passed_ahead(seat);
            let from = count(self.engine.events().len());
            let passed = match self.engine.apply(answer) {
                Ok(passed) => passed,
                // The run ends here with the passes before it: the seat meets the failure itself and can do something else.
                Err(error) => {
                    tracing::error!(?seat, %error, "a pass the game gave for a seat failed");
                    yields.cancel(seat);
                    return Halt::Ask;
                }
            };
            self.banks.watch(self.engine.state());
            self.watch_times();
            stops.left(at, attack, &passed);
            stops.resolved(&on_stack, &passed);
            if own {
                stops.passed(seat);
                self.made.push((seat, from));
            }
            events.extend(passed);
        }
        // Cut short: the next priority decision is sent as it is, so a yield it belongs to ends here instead of
        // leaving a seat that "passes for it" with a prompt to answer.
        if let Some(decision) = self.engine.decision().filter(|d| pace::is_priority(d)) {
            yields.cancel(decision.player);
        }
        Halt::Ask
    }

    /// Whether the pending decision is a priority decision of `seat`.
    pub(crate) fn asks_priority_of(&self, seat: PlayerId) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|p| p.decision.player == seat && pace::is_priority(&p.decision))
    }

    /// A step that changes nothing, so that the pending decision of `seat` meets a new yield and, if the
    /// yield does not pass for it, is issued again with a new id.
    pub(crate) fn restart_decision(&mut self, seat: PlayerId) -> Result<Step, Rejection> {
        self.step(seat, false, |_| Ok(Vec::new()))
            .map_err(|_| Rejection::engine_failed())
    }

    /// Takes back `seat`'s last action, which every other seat agreed to.
    pub(crate) fn take_back(&mut self, seat: PlayerId) -> Result<Step, EngineError> {
        self.step(seat, false, |engine| engine.take_back(seat))
    }

    /// Takes `seat` back to its pass at log position `at` (`Engine::go_back`).
    pub(crate) fn go_back(&mut self, seat: PlayerId, at: u64) -> Result<Step, EngineError> {
        self.step(seat, false, |engine| engine.go_back(seat, at))
    }

    /// Removes `seat` from the game.
    pub(crate) fn concede(&mut self, seat: PlayerId) -> Result<Step, Rejection> {
        self.step(seat, true, |engine| engine.concede(seat))
            .map_err(|error| match error {
                EngineError::NoDecision => {
                    Rejection::new(ErrorCode::BadMessage, "the game is already over")
                }
                EngineError::NotInGame(_) => {
                    Rejection::new(ErrorCode::BadMessage, "you are not in the game")
                }
                _ => Rejection::engine_failed(),
            })
    }

    fn step(
        &mut self,
        origin: PlayerId,
        keep_unchanged: bool,
        run: impl FnOnce(&mut Engine) -> Result<Vec<Event>, EngineError>,
    ) -> Result<Step, EngineError> {
        let before = self.engine.state().twin();
        let checkpoint = self.engine.checkpoint();
        let banks = self.banks.clone();
        let times = self.times.clone();
        let attacker = idle_stops::asked_to_attack(self.engine.decision());
        let events = run(&mut self.engine)?;
        self.banks.watch(self.engine.state());
        self.watch_times();
        let cut = self.engine.cut_since(&checkpoint);
        self.forget_same(cut.is_some());
        let from_seq = count(cut.unwrap_or(self.engine.events().len() - events.len()));
        Ok(Step {
            before,
            checkpoint,
            attacker,
            events,
            from_seq,
            origin,
            keep_unchanged,
            passed: false,
            banks,
            times,
            cut: cut.is_some(),
        })
    }
}

/// The payment the game proposes, as an answer.
fn proposed() -> Answer {
    Answer::PayMana(mtg_engine::decision::PayChoice::Auto)
}

#[cfg(test)]
mod tests {
    //! Goal: a run of passes stops at its limit with the next priority decision still pending, and a yield that decision belongs to ends there, so the seat is never handed a prompt while the server still "passes for it"; every other seat is left alone; a seat that cannot act at a window where it waits (a spell on the stack, not its own empty main phase) stops the run with its decision held back (never sent, answered or previewed, passed for by the table with its dwell as the clock) until the rules ask it; a payment of nothing is made for a seat out of Full Control after a single press and asked after several picks; a pass for a seat that the engine cannot run ends the run with the passes before it kept, and a server's game leaves a spell that cannot run to the table.
    use super::*;
    use crate::dwell::Dwell;
    use mtg_engine::DecisionKind;
    use mtg_engine::decision::{PayChoice, PriorityAction};
    use mtg_protocol::{FullControlMode, YieldUntil};
    use mtg_testkit::Scenario;
    use mtg_testkit::cards::free_creature;
    use rstest::rstest;

    const SEATS: [PlayerId; 2] = [PlayerId(0), PlayerId(1)];

    fn running() -> Running {
        let setup = Scenario::new(2).setup().unwrap();
        let mut running = Running::new(Engine::new(setup).unwrap(), Pace::MANUAL);
        running.settle(false, Halt::Ask);
        running
    }

    fn yielding(running: &Running, seats: &[PlayerId]) -> Yields {
        let mut yields = Yields::new(2);
        for seat in seats {
            yields.start(*seat, YieldUntil::EndOfTurn, running.engine.state());
        }
        yields
    }

    #[rstest]
    #[case::the_cut_lands_on_a_seat_that_yields(2, &[SEATS[0], SEATS[1]], &[SEATS[1]])]
    #[case::the_cut_lands_on_a_seat_that_does_not(1, &[SEATS[0]], &[SEATS[0]])]
    fn the_cut_ends_the_yield_of_the_seat_whose_decision_is_next(
        #[case] limit: usize,
        #[case] before: &[PlayerId],
        #[case] after: &[PlayerId],
    ) {
        let mut running = running();
        let mut yields = yielding(&running, before);
        let mut events = Vec::new();
        running.skip_up_to(limit, &mut events, &mut Stops::new(2), &mut yields);
        let passes = events
            .iter()
            .filter(|event| matches!(event, Event::PriorityPassed { .. }))
            .count();
        assert_eq!(passes, limit, "one pass for each of the limit");
        let held: Vec<PlayerId> = SEATS
            .into_iter()
            .filter(|seat| yields.get(*seat).is_some())
            .collect();
        assert_eq!(held, after);
        assert!(
            running.engine.decision().is_some(),
            "the decision is still there to be sent"
        );
    }

    #[test]
    fn without_a_limit_in_the_way_the_run_goes_on_until_a_seat_must_decide() {
        let mut running = running();
        let mut yields = yielding(&running, &[SEATS[0]]);
        let mut stops = Stops::new(2);
        stops.set_full_control(SEATS[1], FullControlMode::Held);
        let mut events = Vec::new();
        running.skip_idle(&mut events, &mut stops, &mut yields);
        assert_eq!(events.len(), 1, "seat 1 does not yield and is asked");
        assert_eq!(running.engine.decision().map(|d| d.player), Some(SEATS[1]));
        assert_eq!(yields.get(SEATS[0]), Some(YieldUntil::EndOfTurn));
    }

    /// Seat 0's free instant is on the stack, its rules cannot run, and both seats yield.
    fn failing_spell_on_the_stack() -> (Running, Yields) {
        let failing = mtg_cards::effect::Effect::GainLife {
            who: mtg_cards::refs::Ref::Affected,
            amount: mtg_cards::value::Amount::Fixed(1),
        };
        let spell = mtg_testkit::trigger_cards::with_rules(
            &mtg_testkit::cards::instant("Faulty", 0, &[]),
            vec![mtg_cards::ability::Ability::Spell {
                targets: Vec::new(),
                effects: vec![failing],
            }],
        );
        let setup = Scenario::new(2).hand(0, [spell]).setup().unwrap();
        let mut engine = Engine::new(setup).unwrap();
        let Some(DecisionKind::Priority(options)) =
            engine.decision().map(|decision| decision.kind.clone())
        else {
            panic!("seat 0 holds priority");
        };
        let cast = PriorityAction::CastSpell(options.castable[0]);
        engine.apply(Answer::Priority(cast)).unwrap();
        while !matches!(
            engine.decision().map(|decision| &decision.kind),
            Some(DecisionKind::Priority(_))
        ) {
            engine.apply(Answer::PayMana(PayChoice::Auto)).unwrap();
        }
        let running = Running::new(engine, Pace::MANUAL);
        let yields = yielding(&running, &SEATS);
        (running, yields)
    }

    #[test]
    fn a_pass_for_a_seat_that_fails_keeps_the_passes_before_it_and_asks_the_seat() {
        let (mut running, mut yields) = failing_spell_on_the_stack();
        running.engine.set_fail_soft(false);
        let mut events = Vec::new();
        let halt = running.skip_idle(&mut events, &mut Stops::new(2), &mut yields);
        assert_eq!(halt, Halt::Ask);
        assert_eq!(events, [Event::PriorityPassed { player: SEATS[0] }]);
        assert_eq!(running.engine.decision().map(|d| d.player), Some(SEATS[1]));
        assert_eq!(yields.get(SEATS[1]), None, "the seat is asked");
    }

    #[test]
    fn a_spell_that_cannot_run_never_holds_a_game_at_the_server() {
        let (mut running, mut yields) = failing_spell_on_the_stack();
        let mut events = Vec::new();
        running.skip_idle(&mut events, &mut Stops::new(2), &mut yields);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::AbilityLeftToTable(_)))
        );
        assert_eq!(running.engine.state().stack().len(), 0);
    }

    /// A free instant whose one specification takes `count` targets; none for a spell without targets.
    fn free_bolt(count: u32) -> std::sync::Arc<mtg_cards::CardDefinition> {
        let targets = if count == 0 {
            String::new()
        } else {
            format!(r#"{{"what":"AnyTarget","bounds":{{"min":{count},"max":{count}}}}}"#)
        };
        std::sync::Arc::new(
            mtg_cards::CardDefinition::new("Free Bolt")
                .with_type(mtg_core::card::CardType::Instant)
                .with_mana_cost(mtg_core::mana::ManaCost::default())
                .with_rules(
                    serde_json::from_str(&format!(
                        r#"{{"Spell":{{"targets":[{targets}],"effects":[{{"Draw":{{}}}}]}}}}"#
                    ))
                    .unwrap(),
                ),
        )
    }

    #[rstest]
    #[case::the_card_was_the_only_press(0, true)]
    #[case::one_target_was_pressed(1, true)]
    #[case::several_targets_were_picked(2, false)]
    fn a_payment_of_nothing_is_made_after_a_single_press_out_of_full_control(
        #[case] targets: u32,
        #[case] paid: bool,
    ) {
        let setup = Scenario::new(2)
            .hand(0, [free_bolt(targets)])
            .setup()
            .unwrap();
        let mut engine = Engine::new(setup).unwrap();
        let Some(DecisionKind::Priority(options)) = engine.decision().map(|d| d.kind.clone())
        else {
            panic!("seat 0 holds priority");
        };
        engine
            .apply(Answer::Priority(PriorityAction::CastSpell(
                options.castable[0],
            )))
            .unwrap();
        if let Some(DecisionKind::ChooseTargets(options)) =
            engine.decision().map(|d| d.kind.clone())
        {
            let count = usize::try_from(targets).unwrap();
            engine
                .apply(Answer::ChooseTargets(
                    mtg_engine::choose::TargetChoice::Targets(options.legal[..count].to_vec()),
                ))
                .unwrap();
        }
        let decision = engine.decision().cloned().unwrap();
        assert!(matches!(decision.kind, DecisionKind::PayMana(_)));
        let running = Running::new(engine, Pace::MANUAL);
        let mut stops = Stops::new(2);
        let expected = paid.then_some(Answer::PayMana(PayChoice::Auto));
        assert_eq!(running.auto_answer(&decision, &stops), expected);
        stops.set_full_control(SEATS[0], FullControlMode::Held);
        assert_eq!(
            running.auto_answer(&decision, &stops),
            None,
            "asked in Full Control"
        );
    }

    /// Seat 0 in its first main phase after it cast its free creature: the spell waits on the stack and seat 0 holds
    /// nothing else, so it cannot act at a window where a seat that cannot act waits.
    fn idle_with_a_spell(dwell: Dwell) -> Running {
        let pace = Pace {
            dwell,
            ..Pace::MANUAL
        };
        let setup = Scenario::new(2)
            .hand(0, [free_creature("Spare Bear", 2, 2)])
            .setup()
            .unwrap();
        let mut engine = Engine::new(setup).unwrap();
        let Some(Decision {
            kind: DecisionKind::Priority(options),
            ..
        }) = engine.decision().cloned()
        else {
            panic!("seat 0 holds priority");
        };
        let spell = options.castable[0];
        engine
            .apply(Answer::Priority(PriorityAction::CastSpell(spell)))
            .unwrap();
        engine.apply(Answer::PayMana(PayChoice::Auto)).unwrap();
        let mut running = Running::new(engine, pace);
        running.settle(false, Halt::Ask);
        running
    }

    fn held_back(dwell: Dwell) -> Running {
        let mut running = idle_with_a_spell(dwell);
        assert_eq!(running.settle(false, Halt::Dwell).len(), 0);
        running
    }

    #[test]
    fn a_seat_that_cannot_act_in_its_own_main_phase_with_an_empty_stack_is_passed_for_at_once() {
        // Seat 0's first main phase, nothing in either hand: no dwell, though one is set.
        let pace = Pace {
            dwell: Dwell::fixed(500),
            ..Pace::MANUAL
        };
        let setup = Scenario::new(2).setup().unwrap();
        let mut running = Running::new(Engine::new(setup).unwrap(), pace);
        running.settle(false, Halt::Ask);
        assert_eq!(
            running.verdict_pending(SEATS[0], &Stops::new(2), &Yields::new(2)),
            Some(Verdict::Pass)
        );
        let mut events = Vec::new();
        let halt = running.skip_idle(&mut events, &mut Stops::new(2), &mut Yields::new(2));
        assert_eq!(halt, Halt::Ask, "nothing waits");
        assert!(!events.is_empty(), "seat 0 was passed for");
        assert_eq!(
            running.engine.decision().map(|d| d.player),
            Some(SEATS[1]),
            "until seat 1 draws a land it can play"
        );
    }

    #[test]
    fn the_run_stops_at_a_window_a_seat_cannot_use_and_passes_nothing_for_it() {
        let mut running = idle_with_a_spell(Dwell::fixed(500));
        let mut events = Vec::new();
        let halt = running.skip_idle(&mut events, &mut Stops::new(2), &mut Yields::new(2));
        assert_eq!(halt, Halt::Dwell);
        assert_eq!(events, [], "the pass waits for the dwell");
        assert_eq!(running.engine.decision().map(|d| d.player), Some(SEATS[0]));
    }

    #[test]
    fn with_the_dwell_off_the_run_passes_at_once_and_stops_where_a_seat_must_decide() {
        let mut running = idle_with_a_spell(Dwell::OFF);
        let mut events = Vec::new();
        let halt = running.skip_idle(&mut events, &mut Stops::new(2), &mut Yields::new(2));
        assert_eq!(halt, Halt::Ask);
        assert!(!events.is_empty(), "seat 0's idle windows were passed for");
        assert_eq!(
            running.engine.decision().map(|d| d.player),
            Some(SEATS[1]),
            "until seat 1 draws a land it can play"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_decision_held_back_for_its_dwell_is_not_sent_answered_or_previewed() {
        let mut running = held_back(Dwell::fixed(500));
        let held = running.waiting_on();
        assert_eq!(held, Some(SEATS[0]));
        assert_eq!(
            running.due(),
            Some(Instant::now() + Duration::from_millis(500)),
            "the dwell is its clock"
        );

        let messages = running.sync_messages(SEATS[0]);
        assert!(
            matches!(
                messages.as_slice(),
                [
                    ServerMessage::Snapshot { .. },
                    ServerMessage::Deciding { .. },
                    ServerMessage::DeckPictures { .. }
                ]
            ),
            "a snapshot taken meanwhile does not hand the seat the decision: {messages:?}"
        );
        // Whatever id a client guessed, the decision was never sent to it.
        for guess in 1..=3 {
            let id = DecisionId(guess);
            let refused = running.answer(SEATS[0], id, pace::pass()).unwrap_err();
            assert_eq!(refused.code, ErrorCode::StaleDecision);
            assert!(
                running
                    .preview(SEATS[0], id, &Answer::DeclareBlockers(Vec::new()))
                    .0
                    .is_none()
            );
        }
        assert!(running.asks_priority_of(SEATS[0]));
    }

    #[tokio::test(start_paused = true)]
    async fn the_table_passes_for_a_held_back_seat_as_a_step_of_its_own() {
        let mut running = held_back(Dwell::fixed(500));
        let before = running.engine.events().len();
        let step = running.fall_back().unwrap();
        assert!(step.passed);
        assert_eq!(step.origin, SEATS[0]);
        assert_eq!(step.from_seq, count(before));
        assert!(matches!(
            step.events.first(),
            Some(Event::PriorityPassed { player }) if *player == SEATS[0]
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn a_clock_belongs_to_a_decision_that_is_sent_and_a_dwell_to_one_that_is_held_back() {
        let pace = Pace {
            response: Some(Duration::from_secs(10)),
            ..Pace::MANUAL
        };
        let setup = Scenario::new(2).setup().unwrap();
        let mut running = Running::new(Engine::new(setup).unwrap(), pace);
        // Seat 0 is the active player, so it has no clock; the table's pass for it is the seat's own move.
        let first = running.settle(false, Halt::Ask).remove(0);
        assert_eq!(first.deadline_ms, None);
        let step = running.fall_back().unwrap();
        assert!(step.passed);
        // Seat 1 is not, so a window it is sent has the response clock, and the pass at its end is the same step.
        let afterwards = running.settle(false, Halt::Ask).remove(0);
        assert_eq!(afterwards.decision.player, SEATS[1]);
        assert_eq!(afterwards.deadline_ms, Some(10_000));
        let step = running.fall_back().unwrap();
        assert!(step.passed);
    }

    #[tokio::test(start_paused = true)]
    async fn a_kept_dwell_keeps_its_id_and_time_and_a_new_one_draws_again() {
        let mut running = held_back(Dwell::DEFAULT);
        let (id, due) = (running.pending.as_ref().unwrap().id, running.due());
        tokio::time::advance(Duration::from_millis(100)).await;
        assert_eq!(running.settle(true, Halt::Dwell).len(), 0);
        assert_eq!(running.pending.as_ref().unwrap().id, id);
        assert_eq!(
            running.due(),
            due,
            "a concession elsewhere does not move it"
        );

        assert_eq!(running.settle(false, Halt::Dwell).len(), 0);
        assert_ne!(running.pending.as_ref().unwrap().id, id);
        let wait = running.due().unwrap() - Instant::now();
        let (shortest, longest) = Dwell::DEFAULT.range();
        assert!((shortest..=longest).contains(&wait), "{wait:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn when_the_rules_ask_a_held_back_seat_its_decision_is_issued_with_a_new_id() {
        let mut running = held_back(Dwell::fixed(500));
        let held = running.pending.as_ref().unwrap().id;
        let issued = running.settle(true, Halt::Ask).remove(0);
        assert_ne!(issued.id, held);
        assert_eq!(issued.decision.player, SEATS[0]);
        let messages = running.sync_messages(SEATS[0]);
        assert!(matches!(
            messages.as_slice(),
            [
                ServerMessage::Snapshot { .. },
                ServerMessage::Deciding { .. },
                ServerMessage::Decision { id, .. },
                ServerMessage::DeckPictures { .. },
            ] if *id == issued.id
        ));
        assert!(running.answer(SEATS[0], issued.id, pace::pass()).is_ok());
    }

    #[test]
    fn a_decision_is_held_back_only_while_the_rules_would_pass_for_its_seat() {
        let running = held_back(Dwell::fixed(500));
        let mut stops = Stops::new(2);
        let yields = Yields::new(2);
        let seat = SEATS[0];
        assert_eq!(
            running.verdict_pending(seat, &stops, &yields),
            Some(Verdict::Dwell)
        );
        assert!(running.passes_pending(seat, &stops, &yields));
        assert!(!running.dwell_ends(seat, &stops, &yields));
        assert_eq!(running.verdict_pending(SEATS[1], &stops, &yields), None);

        stops.set_full_control(seat, FullControlMode::NextWindow);
        assert_eq!(
            running.verdict_pending(seat, &stops, &yields),
            Some(Verdict::Ask)
        );
        assert!(running.dwell_ends(seat, &stops, &yields));
        assert!(!running.dwell_ends(SEATS[1], &stops, &yields));

        let mut stopped = Stops::new(2);
        let here = mtg_protocol::Stop {
            side: mtg_protocol::StopSide::Own,
            step: mtg_engine::turn::Step::Main1,
            keep: false,
        };
        stopped.set(seat, here).unwrap();
        assert!(
            running.dwell_ends(seat, &stopped, &yields),
            "a stop here asks"
        );

        let mut yielding = Yields::new(2);
        yielding.start(seat, YieldUntil::EndOfTurn, running.engine.state());
        assert_eq!(
            running.verdict_pending(seat, &Stops::new(2), &yielding),
            Some(Verdict::Pass),
            "a yield hurries the seat and skips the dwell"
        );
    }

    #[test]
    fn a_switched_off_dwell_makes_every_idle_window_a_pass_at_once() {
        let running = idle_with_a_spell(Dwell::OFF);
        let verdict = running.verdict_pending(SEATS[0], &Stops::new(2), &Yields::new(2));
        assert_eq!(verdict, Some(Verdict::Pass));
    }

    #[tokio::test]
    async fn the_dwells_follow_neither_the_game_seed_nor_each_other() {
        // Two games of the same seed and cards draw their dwells apart: the draws come from the operating system.
        let draw = || {
            let mut running = idle_with_a_spell(Dwell::DEFAULT);
            (0..8)
                .map(|_| running.waits.wait(SEATS[0]))
                .collect::<Vec<_>>()
        };
        assert_ne!(draw(), draw());
    }

    #[test]
    fn a_target_answer_is_previewed_as_the_stack_forecast_and_only_for_the_pending_decision() {
        use mtg_engine::choose::{Target, TargetChoice};
        use mtg_engine::stack_forecast::{Change, Fate};
        use mtg_testkit::cards::{burn, mountain};
        let setup = Scenario::new(2)
            .hand(0, [burn("Bolt", 3)])
            .battlefield(0, [mtg_testkit::ready(mountain())])
            .battlefield(1, [mtg_testkit::ready(free_creature("Bear", 2, 2))])
            .setup()
            .unwrap();
        let mut engine = Engine::new(setup).unwrap();
        let Some(Decision {
            kind: DecisionKind::Priority(options),
            ..
        }) = engine.decision().cloned()
        else {
            panic!("seat 0 holds priority");
        };
        engine
            .apply(Answer::Priority(PriorityAction::CastSpell(
                options.castable[0],
            )))
            .unwrap();
        let bear = engine
            .state()
            .objects()
            .find(|o| o.card().name == "Bear")
            .unwrap()
            .reference();
        let mut running = Running::new(engine, Pace::MANUAL);
        running.settle(false, Halt::Ask);
        let id = running.pending.as_ref().unwrap().id;
        let answer = Answer::ChooseTargets(TargetChoice::Targets(vec![Target::Object(bear)]));
        let (combat, changes) = running.preview(SEATS[0], id, &answer);
        assert_eq!(combat, None);
        let said: Vec<&Change> = changes.iter().map(|line| &line.change).collect();
        assert_eq!(
            said,
            [
                &Change::Damage { amount: 3 },
                &Change::Leaves { fate: Fate::Dies }
            ]
        );
        assert_eq!(running.preview(SEATS[1], id, &answer), (None, Vec::new()));
        assert_eq!(
            running.preview(SEATS[0], DecisionId(id.0 + 1), &answer),
            (None, Vec::new())
        );
    }
}
