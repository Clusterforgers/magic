//! The public driver: advance until a player must decide, then validate and apply answers.

pub(crate) mod anyway;
mod equal_run;
mod give_up;
mod log;
mod loop_run;
mod maze_run;
mod pass_round;
mod preview_targets;
pub(crate) mod reading;
mod resting;

use std::sync::Arc;

use mtg_core::ids::{EffectId, ObjectId, PlayerId};

use crate::announce::{
    AnnouncedStep, Announcement, Answered, Next, Pending, Special, What, announce,
};
use crate::answers::{Outcome, handle};
use crate::characteristics::controller_of_object;
use crate::choose::{Choice, Target, TargetChoice};
use crate::decision::{Answer, Decision, DecisionKind, Unplayable};
use crate::effects::{ContinuousEffect, Duration, Modification, Selector};
use crate::error::{EngineError, IllegalAnswer, PreviewError};
use crate::events::Event;
use crate::flow::{Progress, next};
use crate::fold::apply_event;
use crate::forecast::CombatForecast;
use crate::go_back::{GoBackOffer, GoBackRefusal};
use crate::mana_picks::Taking;
use crate::mulligan;
use crate::object::{GameObject, ObjectRef};
use crate::player::LossReason;
use crate::prepared;
use crate::preview::preview_forecast;
use crate::replace::{self, Processed};
use crate::rules::{Rule, RuleEffect};
use crate::setup::GameSetup;
use crate::state::{GameResult, GameState, Stage};
use crate::take_back::{self, LastAction, ManaRun, StepFacts, TakeBackOffer, TakeBackRefusal};
use crate::triggers;
pub(crate) use log::Log;
use reading::Reading;

/// Steps one spell or ability may resolve for without a decision before the engine reports a stall. Steps between
/// resolutions, as ten thousand triggers go on the stack, are bounded by the events they log ([`crate::bound`]).
const MAX_INTERNAL_STEPS: usize = 10_000;
/// Steps in a row that log nothing before the engine reports a stall: the next one would do nothing either.
const MAX_IDLE_STEPS: usize = 100;
/// How many times in a row abilities that trigger on the triggering of abilities are looked for.
const MAX_TRIGGER_CHAIN: usize = 16;

/// Where an engine stood before a step; [`Engine::restore`] returns it to that point.
#[derive(Debug, Clone)]
pub struct Checkpoint {
    mark: usize,
    decision: Option<Decision>,
    pending: Option<Pending>,
    paused: Option<Box<Pending>>,
    taking: Option<Box<Taking>>,
    held: Option<Held>,
    last: Option<LastAction>,
    mana_run: Option<ManaRun>,
    passes: Vec<crate::go_back::PassPoint>,
    rewinds: usize,
}

/// A batch of events the replacement step has questions about: the batch waits, and the answers so far are kept, until
/// the step needs no more (`replace::process`).
#[derive(Debug, Clone)]
struct Held {
    proposed: Vec<Event>,
    journal: Vec<(PlayerId, Choice)>,
}

/// Replays `events` over the initial state of `setup`.
pub fn replay(setup: &GameSetup, events: &[Event]) -> Result<GameState, EngineError> {
    replay_all(setup, events.iter())
}

/// [`replay`] of the events an iterator gives.
fn replay_all<'a>(
    setup: &GameSetup,
    events: impl Iterator<Item = &'a Event>,
) -> Result<GameState, EngineError> {
    let mut state = GameState::from_setup(setup)?;
    for event in events {
        apply_event(&mut state, event)?;
    }
    Ok(state)
}

/// Refuses the answer that takes a triggered ability off the stack, alone or among answers given as one: a target is
/// legal whenever the question is asked, so the player chooses one (CR 603.3d).
fn no_trigger_removed(answer: &Answer) -> Result<(), EngineError> {
    match answer {
        Answer::ChooseTargets(TargetChoice::Remove) => {
            Err(IllegalAnswer::NotOffered("remove").into())
        }
        Answer::AsOne(answers) => answers.iter().try_for_each(no_trigger_removed),
        _ => Ok(()),
    }
}

/// The `events` that finish the announcement `pending`, behind the log notes it gathered.
fn noted(pending: Option<Pending>, events: Vec<Event>) -> Vec<Event> {
    let Some(pending) = pending.filter(|pending| !pending.done.aim_notes.is_empty()) else {
        return events;
    };
    let mut all = pending.done.aim_notes;
    all.extend(events);
    all
}

/// Whether `events` all apply one after the other to a copy of `state`.
fn applies(state: &GameState, events: &[Event]) -> bool {
    let mut probe = state.clone();
    events
        .iter()
        .all(|event| apply_event(&mut probe, event).is_ok())
}

/// A running game: state, the event log that produced it, and the decision it is waiting on.
#[derive(Debug)]
pub struct Engine {
    /// Shared, so a copy of the engine costs no copy of the decks.
    setup: Arc<GameSetup>,
    state: GameState,
    events: Log,
    decision: Option<Decision>,
    /// The decision as the players see it: asked of the player who answers it, which a control of its player changes
    /// (`player_control::answerer`).
    shown: Option<Decision>,
    pending: Option<Pending>,
    /// The payment set aside while a mana ability activated during it resolves (`PayChoice::Activate`).
    paused: Option<Box<Pending>>,
    /// The payment whose mana abilities ask what they take (`mana_picks.rs`), while the decision is that question.
    taking: Option<Box<Taking>>,
    held: Option<Held>,
    /// The open `Together` batch: where its events begin in the log and the state before them.
    batch: Option<(usize, GameState)>,
    /// The table's last cast, activation or land play, which a take-back may undo.
    last: Option<LastAction>,
    /// The mana abilities the player with priority activated just now, undone with a cast they back out of.
    mana_run: Option<ManaRun>,
    /// The passes given at priority that a player may go back to (`go_back.rs`).
    passes: Vec<crate::go_back::PassPoint>,
    /// Each rewind of the log: where it cut and the events it cut, so a checkpoint from before it can be restored.
    dropped: Vec<(usize, Vec<Event>)>,
    /// Whether backing out of a cast also undoes the mana tapped for it, cutting the log ([`Engine::set_rewind_on_cancel`]).
    rewind_on_cancel: bool,
    /// Whether what cannot be run is left to the table whoever wrote its card ([`Engine::set_fail_soft`]).
    fail_soft: bool,
    /// The priority points of the step, watched for loops (`loops`).
    watch: crate::loops::Watch,
    /// A shortcut is running its iterations: answers are not watched.
    looping: bool,
    /// Which priority decisions of a playout have their options read ([`Engine::set_reading`]).
    reading: Option<Reading>,
    /// The permanents past which a playout ends ([`Engine::set_reading`]).
    crowd: Option<usize>,
}

impl Engine {
    /// Starts a game and runs it to the first decision.
    pub fn new(setup: GameSetup) -> Result<Engine, EngineError> {
        Engine::resume(setup, Vec::new())
    }

    /// Rebuilds a game from its setup and event log, then runs to the next decision; what a stored log leaves out of a
    /// copied card is taken from the setup ([`crate::recall`]).
    pub fn resume(setup: GameSetup, mut events: Vec<Event>) -> Result<Engine, EngineError> {
        crate::recall(&setup, &mut events);
        Engine::resume_shared(Arc::new(setup), events)
    }

    /// [`Engine::resume`] over a setup the engine may share.
    fn resume_shared(setup: Arc<GameSetup>, events: Vec<Event>) -> Result<Engine, EngineError> {
        let state = replay(&setup, &events)?;
        let mut engine = Engine {
            setup,
            state,
            events: events.into(),
            decision: None,
            shown: None,
            pending: None,
            paused: None,
            taking: None,
            held: None,
            batch: None,
            last: None,
            mana_run: None,
            passes: Vec::new(),
            dropped: Vec::new(),
            rewind_on_cancel: false,
            fail_soft: false,
            watch: crate::loops::Watch::default(),
            looping: false,
            reading: None,
            crowd: None,
        };
        engine.advance()?;
        // A loop offer the log ends on is asked again.
        if let Some(offer) = engine.state.loop_offer() {
            let decision = offer.decision();
            engine.set_decision(Some(decision));
        }
        Ok(engine)
    }

    /// The current state.
    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// The state to change outside the log, for a search's copy of the game ([`Engine::redeal`]).
    pub(crate) fn state_mut(&mut self) -> &mut GameState {
        &mut self.state
    }

    /// Fingerprint of the current state.
    pub fn state_hash(&self) -> u64 {
        self.state.state_hash()
    }

    /// Every event so far, from the start of the game.
    pub fn events(&self) -> &[Event] {
        self.events.all()
    }

    /// How many events there are so far.
    pub fn logged(&self) -> usize {
        self.events.len()
    }

    /// The events from `from` on, none when the log is no longer.
    pub fn events_since(&self, from: usize) -> &[Event] {
        self.events.since(from)
    }

    /// [`events`](Engine::events) to go through from either end: in a copy of a game it reads the log it shares in place.
    pub fn log(&self) -> impl DoubleEndedIterator<Item = &Event> + Clone {
        self.events.iter()
    }

    /// The setup the game was created from.
    pub fn setup(&self) -> &GameSetup {
        &self.setup
    }

    /// Whether the pending decision is a question of the replacement step: the events it is about are not applied yet, so
    /// the state is not settled (a creature that is to die is still in play).
    pub const fn replacing(&self) -> bool {
        self.held.is_some()
    }

    /// Whether a spell, ability or attack is being announced: the decision asks the next question of it. State-based
    /// actions wait for its end (CR 704.3), so what a manual action changed meanwhile is not settled yet.
    pub const fn announcing(&self) -> bool {
        self.pending.is_some()
    }

    /// The announcement under way, when the decision asks its own player its next question.
    fn being_announced(&self) -> Option<(&Pending, &Decision)> {
        let pending = self.pending.as_ref().filter(|_| self.held.is_none())?;
        let decision = self.decision.as_ref()?;
        (decision.player == pending.player).then_some((pending, decision))
    }

    /// The answers `seat` gave so far to the spell or ability it is announcing, or the piles it made so far of those a
    /// resolving effect has it make, in order, each with the way back to it ([`Answer::Back`]); empty for every other seat and at any other decision.
    pub fn announced_steps(&self, seat: PlayerId) -> Vec<AnnouncedStep> {
        if self.shown.as_ref().map(|shown| shown.player) != Some(seat) {
            return Vec::new();
        }
        if let Some((pending, decision)) = self.being_announced() {
            return pending.steps(&self.state, self.events.all(), decision.kind.can_undo());
        }
        self.piles_made().unwrap_or_default()
    }

    /// The piles made so far by the player who is asked for the next one, `None` at any other question.
    fn piles_made(&self) -> Option<Vec<AnnouncedStep>> {
        let asked = self
            .decision
            .as_ref()
            .filter(|_| self.pending.is_none() && self.held.is_none())?;
        crate::resolve::piles_made(&self.state, asked)
    }

    /// How many answers led to the pending question since the first one its player can go back to; `None` at a decision
    /// that no announcement and no separation into piles asks.
    pub fn answers_taken(&self) -> Option<usize> {
        match self.announcement() {
            Some((_, answers)) => Some(answers),
            None => self.piles_made().map(|piles| piles.len()),
        }
    }

    /// What the seat that is asked now announces and how many answers it took, while it may back out of it: the table is
    /// told what began it and none of its questions. `None` at any other decision.
    pub fn announcement(&self) -> Option<(Announcement, usize)> {
        let (pending, _) = self.being_announced()?;
        Some((pending.announcement()?, pending.taken()))
    }

    /// Whether the pending question is the payment of an announced spell or ability that can be made in one way only
    /// (`mana_sole.rs`), so it asks nothing.
    pub fn pays_one_way(&self) -> bool {
        self.announcement().is_some()
            && self.decision.as_ref().is_some_and(|decision| {
                matches!(&decision.kind, crate::decision::DecisionKind::PayMana(options)
                    if !options.attack && !options.block
                        && crate::mana_sole::pays_one_way(&self.state, decision.player, options))
            })
    }

    /// The payment of an announced spell or ability that leaves its payer at least as well off as every other
    /// (`mana_best.rs`), so the pending question asks nothing; `None` where payments differ in what they leave.
    pub fn best_payment(&self) -> Option<crate::mana::Payment> {
        self.announcement()?;
        let decision = self.decision.as_ref()?;
        match &decision.kind {
            crate::decision::DecisionKind::PayMana(options)
                if !options.attack && !options.block =>
            {
                crate::mana_best::best_payment(&self.state, decision.player, options)
            }
            _ => None,
        }
    }

    /// What the payment of an announced spell or ability puts at stake for its payer (`mana_stakes.rs`), who alone may be
    /// told; `None` where no payment is asked or its ways are too many to compare.
    pub fn payment_stakes(&self) -> Option<crate::mana_stakes::Stakes> {
        self.announcement()?;
        let decision = self.decision.as_ref()?;
        match &decision.kind {
            crate::decision::DecisionKind::PayMana(options)
                if !options.attack && !options.block =>
            {
                crate::mana_stakes::stakes(&self.state, decision.player, options)
            }
            _ => None,
        }
    }

    /// The pending decision; `None` once the game is over.
    pub fn decision(&self) -> Option<&Decision> {
        self.shown.as_ref()
    }

    /// The spell or ability the pending decision announces, before it is on the stack.
    pub fn announced_now(&self) -> Option<crate::Announcing<'_>> {
        self.pending.as_ref()?.announcing(&self.state)
    }

    /// What the pending decision announces, while one does.
    pub(crate) fn pending_announcement(&self) -> Option<&Pending> {
        self.pending.as_ref()
    }

    /// The targets that X counts, while the pending decision asks for that X: every one that may be chosen, from the
    /// least X to the greatest.
    pub(crate) fn targets_of_x(&self) -> Option<crate::choose::TargetOptions> {
        let (pending, decision) = self.being_announced()?;
        match &decision.kind {
            crate::decision::DecisionKind::ChooseNumber(options) => {
                pending.targets_of_x(&self.state, options)
            }
            _ => None,
        }
    }

    /// The targets of the specifications after the one the pending decision asks for, where they hang on nothing chosen
    /// before them (`Pending::targets_after`).
    pub(crate) fn targets_after(&self) -> Option<Vec<crate::choose::LaterTargets>> {
        let (pending, decision) = self.being_announced()?;
        match &decision.kind {
            crate::decision::DecisionKind::ChooseTargets(options) => {
                Some(pending.targets_after(&self.state, options)).filter(|later| !later.is_empty())
            }
            _ => None,
        }
    }

    /// The targets each choice the pending decision offers leads to at once (`Pending::targets_of_choices`).
    pub(crate) fn targets_of_choices(&self) -> Option<Vec<crate::choose::ChoiceTargets>> {
        let (pending, decision) = self.being_announced()?;
        Some(pending.targets_of_choices(&self.state, &decision.kind)).filter(|all| !all.is_empty())
    }

    /// The target that follows the card the pending decision asks for to pay a cost (`Pending::target_after_card`).
    pub(crate) fn target_after_card(&self) -> Option<crate::choose::TargetOptions> {
        let (pending, decision) = self.being_announced()?;
        match &decision.kind {
            crate::decision::DecisionKind::ChooseCards(options) => {
                pending.target_after_card(&self.state, options)
            }
            _ => None,
        }
    }

    /// The announcement as it stands with its question, to go back to if one of several answers is refused.
    pub(crate) fn announcement_now(&self) -> Option<(Pending, Decision)> {
        let (pending, decision) = self.being_announced()?;
        Some((pending.clone(), decision.clone()))
    }

    /// Goes back to `before`, an announcement whose later answers logged nothing; `false` when there is none.
    pub(crate) fn announce_from(&mut self, before: Option<(Pending, Decision)>) -> bool {
        let Some((pending, decision)) = before else {
            return false;
        };
        self.pending = Some(pending);
        self.set_decision(Some(decision));
        true
    }

    /// The cards that pay a cost as often as it is paid, while the pending decision asks how often.
    pub(crate) fn cards_of_times(&self) -> Option<crate::choose::CardsOptions> {
        let (pending, decision) = self.being_announced()?;
        match &decision.kind {
            crate::decision::DecisionKind::ChooseNumber(options) => {
                pending.cards_of_times(&self.state, options)
            }
            _ => None,
        }
    }

    /// The pending decision as the engine asks it: of the player it is about, whoever answers it (CR 722).
    pub fn decision_owned(&self) -> Option<&Decision> {
        self.decision.as_ref()
    }

    /// Sets the pending decision and the form the players see.
    fn set_decision(&mut self, decision: Option<Decision>) {
        self.shown = decision.as_ref().map(|decision| Decision {
            player: crate::player_control::answerer(&self.state, decision),
            kind: decision.kind.clone(),
        });
        self.decision = decision;
        self.taking = None;
    }

    /// Every decision the game waits on now: in the opening each seat with a question (keep or mulligan, the cards to
    /// bottom, a scry) is asked at once, [`decision`](Engine::decision) first; otherwise that decision alone.
    pub fn decisions(&self) -> Vec<Decision> {
        if self.opening() {
            return mulligan::open_decisions(&self.state);
        }
        let mut asked: Vec<Decision> = self.shown.iter().cloned().collect();
        asked.extend(self.team_priority().into_iter().map(|(shown, _)| shown));
        asked
    }

    /// The priority decisions of the holder's teammates who hold their team's priority with them (CR 805.5), each as
    /// its answerer sees it and as the engine asks it; empty unless the pending decision is a plain priority decision.
    fn team_priority(&self) -> Vec<(Decision, Decision)> {
        if !self.asks_plain_priority() {
            return Vec::new();
        }
        self.state
            .priority_holders()
            .into_iter()
            .skip(1)
            .map(|player| self.priority_of(player))
            .collect()
    }

    /// Whether the game waits for a plain priority decision: nothing is announced or replaced and no loop is offered.
    pub(crate) fn asks_plain_priority(&self) -> bool {
        self.pending.is_none()
            && self.held.is_none()
            && self.state.loop_offer().is_none()
            && self
                .decision
                .as_ref()
                .is_some_and(|d| matches!(d.kind, crate::decision::DecisionKind::Priority(_)))
    }

    /// The priority decision `player` has with priority now, as its answerer sees it and as the engine asks it.
    pub(crate) fn priority_of(&self, player: PlayerId) -> (Decision, Decision) {
        let mut options = crate::priority::priority_decision_options(&self.state, player);
        options.undo_mana = self.mana_undo(player);
        let owned = Decision {
            player,
            kind: crate::decision::DecisionKind::Priority(Box::new(options)),
        };
        let shown = Decision {
            player: crate::player_control::answerer(&self.state, &owned),
            kind: owned.kind.clone(),
        };
        (shown, owned)
    }

    /// Validates `player`'s answer to its decision among [`decisions`](Engine::decisions) and advances, as
    /// [`apply`](Engine::apply) does for [`decision`](Engine::decision). The log keeps the order the answers came in.
    pub fn apply_for(
        &mut self,
        player: PlayerId,
        answer: Answer,
    ) -> Result<Vec<Event>, EngineError> {
        no_trigger_removed(&answer)?;
        self.apply_late(player, answer)
    }

    /// [`apply_for`](Engine::apply_for) with the answer the table gives for a seat whose time ran out, which alone may
    /// take a triggered ability off the stack that has a legal target ([`TargetChoice::Remove`]): a player has to choose
    /// one (CR 603.3d).
    pub fn apply_late(
        &mut self,
        player: PlayerId,
        answer: Answer,
    ) -> Result<Vec<Event>, EngineError> {
        let primary = self.shown.as_ref().ok_or(EngineError::NoDecision)?;
        if primary.player == player {
            return self.apply_any(answer);
        }
        if !self.opening() {
            let side = self
                .team_priority()
                .into_iter()
                .find(|(shown, _)| shown.player == player)
                .map(|(_, owned)| owned)
                .ok_or(EngineError::NoDecision)?;
            return self.apply_to(Some(&side), answer);
        }
        let decision =
            mulligan::seat_decision(&self.state, player).ok_or(EngineError::NoDecision)?;
        let outcome = handle(&self.state, None, false, &decision, answer)?;
        let checkpoint = self.checkpoint();
        let result = self.run(outcome, player).and_then(|()| self.advance());
        self.finish(checkpoint, result)
    }

    /// Whether the opening is asking its questions: each seat answers its own, in any order.
    fn opening(&self) -> bool {
        self.state.stage() == Stage::Mulligan
            && self.decision.is_some()
            && self.pending.is_none()
            && self.held.is_none()
    }

    /// The result once the game has ended.
    pub fn result(&self) -> Option<GameResult> {
        self.state.result()
    }

    /// Validates `answer` against the pending decision and advances to the next one.
    ///
    /// Illegal answers return an error and leave the engine untouched. On success returns every
    /// event produced, including the automatic steps that followed the answer.
    pub fn apply(&mut self, answer: Answer) -> Result<Vec<Event>, EngineError> {
        no_trigger_removed(&answer)?;
        let events = self.apply_any(answer);
        self.events.settle();
        events
    }

    /// [`apply`](Engine::apply) with any answer, also the table's own.
    fn apply_any(&mut self, answer: Answer) -> Result<Vec<Event>, EngineError> {
        if self.state.loop_offer().is_some() && !self.looping {
            return self.answer_loop(answer);
        }
        if let Answer::AsOne(answers) = answer {
            return self.apply_as_one(answers);
        }
        if let Some(taking) = self.taking.clone() {
            return self.apply_taking(*taking, answer);
        }
        let taking = self
            .decision
            .as_ref()
            .and_then(|decision| Taking::begin(&self.state, decision, &answer));
        if let Some(taking) = taking {
            self.ask_taking(taking);
            return Ok(Vec::new());
        }
        self.apply_to(None, answer)
    }

    /// Asks what a mana ability of the payment takes: nothing is logged, since the payment is not made yet.
    fn ask_taking(&mut self, taking: Taking) {
        self.set_decision(Some(taking.decision()));
        self.taking = Some(Box::new(taking));
    }

    /// Answers the question of `taking`: the next one is asked, or the payment is made with what was chosen. Any other
    /// answer is one to the payment itself.
    fn apply_taking(&mut self, taking: Taking, answer: Answer) -> Result<Vec<Event>, EngineError> {
        let asked = taking.clone();
        let (payment, answer) = match answer {
            // No card backs out of the payment, as it does at every other question of an announcement.
            Answer::ChooseCards(choice)
                if choice.0.is_empty() && taking.payment.kind.can_undo() =>
            {
                (taking.payment, Answer::Undo)
            }
            Answer::ChooseCards(choice) => match taking.choose(&self.state, &choice)? {
                Ok(next) => {
                    self.ask_taking(next);
                    return Ok(Vec::new());
                }
                Err(paid) => paid,
            },
            other => (taking.payment, other),
        };
        self.set_decision(Some(payment));
        let result = self.apply_to(None, answer);
        if result.is_err() {
            // The refused answer leaves the question as it was.
            self.ask_taking(asked);
        }
        result
    }

    /// [`apply`](Engine::apply) to `side`, a decision asked beside the pending one, or else to the pending one.
    fn apply_to(
        &mut self,
        side: Option<&Decision>,
        answer: Answer,
    ) -> Result<Vec<Event>, EngineError> {
        let decision = match side {
            Some(decision) => decision,
            None => self.decision.as_ref().ok_or(EngineError::NoDecision)?,
        };
        if let Answer::Priority(crate::decision::PriorityAction::UndoMana(source)) = answer
            && matches!(decision.kind, crate::decision::DecisionKind::Priority(_))
        {
            return self.undo_mana(decision.player, source);
        }
        let watched = self.loop_how(decision, &answer).map(|how| {
            let equal = how == crate::loops::How::Chose
                && crate::loops::between_equals(&self.state, decision);
            let every = crate::loops::attack::every(&self.state, decision, &answer);
            (how, equal, decision.kind.name(), answer.clone(), every)
        });
        let given = answer.clone();
        let outcome = handle(
            &self.state,
            // A question of the replacement step (a manual action mid-announcement moved a permanent in) is not one of
            // the announcement, even of a player who is announcing.
            self.pending.as_ref().filter(|_| self.held.is_none()),
            self.held.is_some(),
            decision,
            answer,
        )?;
        // The way back is found before anything changes, so a refusal leaves the engine as it was.
        let mut back = None;
        if let (Outcome::StepBack(n), Some(pending)) = (&outcome, self.pending.as_ref()) {
            let to = usize::try_from(*n)
                .ok()
                .and_then(|n| pending.back(&self.state, self.events.all(), n));
            back = Some(to.ok_or(crate::error::IllegalAnswer::NotOffered("a step back"))?);
        }
        let announced = self
            .pending
            .as_ref()
            .filter(|_| self.held.is_none() && Answered::of_kind(&outcome))
            .map(|pending| {
                let (at, rng) = (self.events.len(), self.state.rng_index());
                pending.given(decision, given.clone(), at, rng)
            });
        let player = decision.player;
        let priority = matches!(decision.kind, crate::decision::DecisionKind::Priority(_));
        let pass = given == Answer::Priority(crate::decision::PriorityAction::Pass);
        if given == Answer::Undo
            && matches!(outcome, Outcome::CancelCast)
            && let Some(from) = self.mana_run_to_undo(player)
        {
            return self.rewind(from, None);
        }
        let checkpoint = self.checkpoint();
        let (mark, rng) = (checkpoint.mark, self.state.rng_index());
        let place = crate::go_back::Place {
            turn: self.state.turn().number(),
            step: self.state.turn().step(),
            active: self.state.turn().active(),
        };
        if back.is_some() {
            self.pending = back;
        }
        // The answer to a question of the replacement step goes on with a batch the game itself proposed.
        let proposed = self.held.is_some();
        let ran = match self.run(outcome, player) {
            Err(error) if proposed => self.give_up(mark, None, error),
            ran => ran,
        };
        let result = ran.and_then(|()| {
            if let (Some(given), Some(pending)) = (announced, self.pending.as_mut()) {
                pending.note(given);
            }
            self.advance()
        });
        let mut events = self.finish(checkpoint, result)?;
        let step = StepFacts {
            player,
            priority,
            pass,
            mark,
            rng,
            events: &events,
        };
        self.last =
            take_back::next_last(self.last.take(), &self.state, self.mana_run.as_ref(), &step);
        self.mana_run = take_back::next_run(self.mana_run.take(), &step);
        self.passes = crate::go_back::next_passes(std::mem::take(&mut self.passes), &step, place);
        if let Some((how, equal, kind, answer, every)) = watched {
            let taken = crate::loops::Taken {
                player,
                kind,
                answer,
                how,
                every,
                equal,
            };
            self.watch_loops(taken, &mut events)?;
        }
        Ok(events)
    }

    /// The sources `player` tapped for mana at priority since they last did anything else, each with why its mana
    /// ability cannot be undone, if it cannot (`mana_undo.rs`); empty unless they hold priority now (alone or with their team). It lives in this
    /// engine only: a rebuilt engine offers nothing, as it offers no take-back.
    pub fn mana_undo(&self, player: PlayerId) -> Vec<crate::mana_undo::ManaUndo> {
        let holds = self.decision.as_ref().is_some_and(|decision| {
            matches!(decision.kind, crate::decision::DecisionKind::Priority(_))
                && (decision.player == player || self.state.priority_holders().contains(&player))
        });
        match self.mana_run.as_ref() {
            Some(run) if holds && run.player == player && self.held.is_none() => {
                crate::mana_undo::offers(run, self.events.all(), &self.state)
            }
            _ => Vec::new(),
        }
    }

    /// [`decision`](Engine::decision) as it is offered: a priority decision lists in `undo_mana` the mana abilities its
    /// player may undo ([`mana_undo`](Engine::mana_undo)).
    pub fn offered_decision(&self) -> Option<Decision> {
        let mut shown = self.shown.clone()?;
        if let crate::decision::DecisionKind::Priority(options) = &mut shown.kind
            && let Some(decision) = self.decision.as_ref()
        {
            options.undo_mana = self.mana_undo(decision.player);
        }
        Some(shown)
    }

    /// Undoes `player`'s mana ability of `source` (`PriorityAction::UndoMana`), when [`mana_undo`](Engine::mana_undo)
    /// offers it with no refusal: the game is rebuilt from the log without its events, the events after it are kept and
    /// `ManaUndone` is logged. Returns the events after the cut, which [`cut_since`](Engine::cut_since) places.
    fn undo_mana(&mut self, player: PlayerId, source: ObjectId) -> Result<Vec<Event>, EngineError> {
        crate::mana_undo::check(&self.mana_undo(player), source)?;
        let not_offered =
            || EngineError::from(crate::error::IllegalAnswer::NotOffered("mana to undo"));
        let run = self.mana_run.clone().ok_or_else(not_offered)?;
        let index = run
            .taps
            .iter()
            .rposition(|tap| tap.source == source)
            .ok_or_else(not_offered)?;
        let tap = run.taps[index];
        let to = tap.to.min(self.events.len());
        let from = tap.from.min(to);
        let kept = {
            let log = self.events.all();
            [&log[..from], &log[to..]].concat()
        };
        let mut rebuilt = Engine::resume_shared(Arc::clone(&self.setup), kept)?;
        rebuilt.commit(vec![Event::ManaUndone { player, source }])?;
        rebuilt.advance()?;
        let cut = self.events.split_off(from);
        rebuilt.dropped = std::mem::take(&mut self.dropped);
        rebuilt.dropped.push((from, cut));
        rebuilt.rewind_on_cancel = self.rewind_on_cancel;
        rebuilt.fail_soft = self.fail_soft;
        rebuilt.last = self.last.take();
        rebuilt.mana_run = Some(crate::mana_undo::without(&run, index));
        *self = rebuilt;
        Ok(self.events.since(from).to_vec())
    }

    /// Where the mana abilities `player` activated just before the cast they back out of begin, when the log can be cut
    /// back to there: nothing hidden or random came of them.
    fn mana_run_to_undo(&self, player: PlayerId) -> Option<usize> {
        if !self.rewind_on_cancel {
            return None;
        }
        let run = self.mana_run.as_ref().filter(|run| run.player == player)?;
        let casting = self.pending.as_ref().is_some_and(|pending| {
            pending.player == player && matches!(pending.what, What::Spell(_) | What::Ability(_))
        });
        if run.from > self.events.len() {
            return None;
        }
        let since = self.events.since(run.from);
        (casting && take_back::refusal(since, player, run.rng, &self.state).is_none())
            .then_some(run.from)
    }

    /// Lets `Answer::Undo` of a cast also undo the mana abilities its player activated just before it, which cuts the log
    /// ([`cut_since`](Engine::cut_since)); off by default, so a caller that only appends events never sees a cut.
    pub fn set_rewind_on_cancel(&mut self, on: bool) {
        self.rewind_on_cancel = on;
    }

    /// What `player` could take back now, or why nothing can be.
    pub fn take_back_offer(&self, player: PlayerId) -> Result<TakeBackOffer, TakeBackRefusal> {
        if !self.state.ruleset().take_backs() {
            return Err(TakeBackRefusal::Off);
        }
        if self.decision.is_none() {
            return Err(TakeBackRefusal::MovedOn);
        }
        let last = self.last.as_ref().ok_or(TakeBackRefusal::Nothing)?;
        if last.offer.player != player {
            return Err(TakeBackRefusal::OtherPlayerActed);
        }
        if let Some(blocked) = last.blocked {
            return Err(blocked);
        }
        let since = self.events.since(last.from);
        match take_back::refusal(since, player, last.rng, &self.state) {
            Some(refusal) => Err(refusal),
            None => Ok(last.offer.clone()),
        }
    }

    /// Takes back `player`'s last action: the game is rebuilt from the log before it and `TookBack` is logged. Returns
    /// the events after the cut, which [`cut_since`](Engine::cut_since) places.
    pub fn take_back(&mut self, player: PlayerId) -> Result<Vec<Event>, EngineError> {
        let offer = self.take_back_offer(player)?;
        let from = self.last.as_ref().map_or(0, |last| last.from);
        let note = Event::TookBack {
            player,
            kind: offer.kind,
            name: offer.name,
        };
        self.rewind(from, Some(note))
    }

    /// The step `player` may go back to now, or why they cannot: their latest pass in an earlier step whose log
    /// position `chosen` accepts (the server accepts only passes the seat sent itself), with nothing irreversible since.
    pub fn go_back_offer(
        &self,
        player: PlayerId,
        chosen: impl Fn(u64) -> bool,
    ) -> Result<GoBackOffer, GoBackRefusal> {
        if !self.state.ruleset().take_backs() {
            return Err(GoBackRefusal::Off);
        }
        if self.decision.is_none() || self.state.result().is_some() {
            return Err(GoBackRefusal::MovedOn);
        }
        if self.pending.is_some() || self.held.is_some() || self.paused.is_some() {
            return Err(GoBackRefusal::Busy);
        }
        let turn = self.state.turn();
        let now = (turn.number(), turn.step());
        let index = self
            .passes
            .iter()
            .rposition(|point| {
                point.pass
                    && point.player == player
                    && (point.turn, point.step) != now
                    && chosen(point.offer().at)
            })
            .ok_or(GoBackRefusal::Nothing)?;
        let point = &self.passes[index];
        let since = self.events.since(point.from);
        let after = &self.passes[index + 1..];
        if let Some(refusal) = crate::go_back::refusal_in(since, after, player) {
            return Err(refusal);
        }
        if self.state.rng_index() != point.rng {
            return Err(GoBackRefusal::Random);
        }
        Ok(point.offer())
    }

    /// The players other than `player` who passed after log position `at`, whoever gave the pass, as far as the passes
    /// kept for going back reach.
    pub fn passed_since(&self, player: PlayerId, at: u64) -> Vec<PlayerId> {
        let mut passed: Vec<PlayerId> = Vec::new();
        for point in &self.passes {
            let after = u64::try_from(point.from).is_ok_and(|from| from > at);
            if after && point.pass && point.player != player && !passed.contains(&point.player) {
                passed.push(point.player);
            }
        }
        passed
    }

    /// Takes `player` back to their pass at log position `at` ([`go_back_offer`](Engine::go_back_offer) must offer
    /// it): the game is rebuilt from the log before it and `WentBack` is logged. The passes before it stay within reach,
    /// and so does a take-back of an action before it. Returns the events after the cut, which
    /// [`cut_since`](Engine::cut_since) places.
    pub fn go_back(&mut self, player: PlayerId, at: u64) -> Result<Vec<Event>, EngineError> {
        let offer = self.go_back_offer(player, |point| point == at)?;
        let from = usize::try_from(offer.at).unwrap_or(usize::MAX);
        let passes: Vec<_> = self
            .passes
            .iter()
            .copied()
            .filter(|point| point.from < from)
            .collect();
        let last = self.last.clone().filter(|last| last.from < from);
        let note = Event::WentBack {
            player,
            step: offer.step,
            active: offer.active,
        };
        let events = self.rewind(from, Some(note))?;
        self.passes = passes;
        self.last = last;
        Ok(events)
    }

    /// Rebuilds the game from the log up to `from`, logs `note` if any, and keeps the cut events for a restore.
    fn rewind(&mut self, from: usize, note: Option<Event>) -> Result<Vec<Event>, EngineError> {
        let from = from.min(self.events.len());
        let mut rebuilt = Engine::resume_shared(
            Arc::clone(&self.setup),
            self.events.before(from).cloned().collect(),
        )?;
        if let Some(note) = note {
            rebuilt.commit(vec![note])?;
            rebuilt.advance()?;
        }
        let cut = self.events.split_off(from);
        rebuilt.dropped = std::mem::take(&mut self.dropped);
        rebuilt.rewind_on_cancel = self.rewind_on_cancel;
        rebuilt.fail_soft = self.fail_soft;
        rebuilt.dropped.push((from, cut));
        *self = rebuilt;
        Ok(self.events.since(from).to_vec())
    }

    /// Where the log was cut back to since `checkpoint`, if a rewind cut it: the events from there on replace those
    /// stored.
    pub fn cut_since(&self, checkpoint: &Checkpoint) -> Option<usize> {
        self.dropped
            .get(checkpoint.rewinds..)
            .and_then(|cuts| cuts.iter().map(|(at, _)| *at).min())
    }

    /// What combat damage would do if `seat` gave `answer` to the decision it faces now, without giving it.
    ///
    /// Only a pending attack or block can be previewed. The answer is validated exactly as [`apply`](Engine::apply)
    /// would, so an illegal one is an error and never a forecast. The engine is not touched: no event is logged,
    /// no random number is drawn and the state hash stays as it is.
    pub fn preview_forecast(
        &self,
        seat: PlayerId,
        answer: &Answer,
    ) -> Result<CombatForecast, PreviewError> {
        let decision = self.decision.as_ref().ok_or(PreviewError::NoDecision)?;
        if self.shown.as_ref().map(|shown| shown.player) != Some(seat) {
            return Err(PreviewError::NotYourDecision(seat));
        }
        preview_forecast(&self.state, decision, answer)
    }

    /// Removes `player` from the game at once, with a teammate who shares their life total (CR 104.3a, 810.8a); a player may concede at any time.
    ///
    /// Returns the events produced: the loss, what follows from it (their objects leaving, the end
    /// of the turn if it was theirs, the end of the game if one player remains) and the advance to
    /// the next decision. A cast the engine was waiting to see paid for is abandoned. On error the
    /// engine is untouched.
    pub fn concede(&mut self, player: PlayerId) -> Result<Vec<Event>, EngineError> {
        if self.decision.is_none() {
            return Err(EngineError::NoDecision);
        }
        if !self.state.is_alive(player) {
            return Err(EngineError::NotInGame(player));
        }
        let checkpoint = self.checkpoint();
        self.pending = None;
        // A team with one life total loses as one (CR 810.8a), whatever is resolving.
        let mates = self.state.life_sharers(player).into_iter();
        let lost = std::iter::once(player)
            .chain(mates.filter(|mate| *mate != player && self.state.is_alive(*mate)))
            .map(|player| Event::PlayerLost {
                player,
                reason: LossReason::Conceded,
            })
            .collect();
        let result = self.commit(lost).and_then(|()| self.advance());
        let events = self.finish(checkpoint, result)?;
        self.acted_aside(player);
        Ok(events)
    }

    /// Notes that `player` did something outside the take-back records: a later take-back cannot undo it.
    fn acted_aside(&mut self, player: PlayerId) {
        self.watch.clear();
        self.last = take_back::acted_aside(self.last.take(), player);
        self.mana_run = None;
        self.passes.clear();
    }

    /// Applies `player`'s manual action out of band, whoever the pending decision belongs to (`manual.rs`).
    ///
    /// The action is checked like `PriorityAction::Manual`, committed through the replacement step and trigger
    /// detection, and the engine advances again: state-based actions run where the rules check them, and the pending
    /// decision is recomputed from the new state (a cast in progress keeps its answers and asks its next question
    /// again). Refused while a replacement question holds a batch (`ManualRefusal::Settling`), before the first turn,
    /// for a seat out of the game and once the game is over. On error the engine is untouched.
    pub fn manual(
        &mut self,
        player: PlayerId,
        action: &crate::manual::ManualAction,
    ) -> Result<Vec<Event>, EngineError> {
        use crate::error::IllegalAnswer;
        use crate::manual::{ManualRefusal, events};
        let refused = |refusal: ManualRefusal| EngineError::from(IllegalAnswer::Manual(refusal));
        if self.decision.is_none() {
            return Err(EngineError::NoDecision);
        }
        if !self.state.is_alive(player) {
            return Err(EngineError::NotInGame(player));
        }
        if self.state.stage() != crate::state::Stage::Turns {
            return Err(refused(ManualRefusal::NotStarted));
        }
        if self.held.is_some() {
            return Err(refused(ManualRefusal::Settling));
        }
        let made = events(&self.state, player, action).map_err(refused)?;
        let checkpoint = self.checkpoint();
        // A triggered ability goes on the stack whatever else changes (CR 603.3); a spell or activation is checked.
        if let Some(pending) = self.pending.as_mut() {
            pending.touched |= !matches!(pending.what, What::Trigger(_));
            pending.unsettle();
        }
        let result = self.commit(made).and_then(|()| self.advance());
        let events = self.finish(checkpoint, result)?;
        self.acted_aside(player);
        Ok(events)
    }

    /// Notes the current position so that the steps taken after it can be undone with [`restore`](Engine::restore).
    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            mark: self.events.len(),
            decision: self.decision.clone(),
            pending: self.pending.clone(),
            paused: self.paused.clone(),
            taking: self.taking.clone(),
            held: self.held.clone(),
            last: self.last.clone(),
            mana_run: self.mana_run.clone(),
            passes: self.passes.clone(),
            rewinds: self.dropped.len(),
        }
    }

    /// Undoes every step taken since `checkpoint`: the log is cut back and the state rebuilt from it.
    ///
    /// The checkpoint must come from this engine and not lie beyond the current log. Callers use
    /// this when persisting a step fails, so the in-memory game never runs ahead of the store.
    pub fn restore(&mut self, checkpoint: Checkpoint) -> Result<(), EngineError> {
        while self.dropped.len() > checkpoint.rewinds {
            if let Some((at, cut)) = self.dropped.pop() {
                self.events.truncate(at);
                self.events.extend(cut);
            }
        }
        if checkpoint.mark > self.events.len() {
            return Err(EngineError::InvalidEvent(format!(
                "checkpoint at event {} lies beyond the log of {} events",
                checkpoint.mark,
                self.events.len()
            )));
        }
        let state = replay_all(&self.setup, self.events.before(checkpoint.mark))?;
        self.events.truncate(checkpoint.mark);
        self.state = state;
        self.set_decision(checkpoint.decision);
        self.pending = checkpoint.pending;
        self.paused = checkpoint.paused;
        self.taking = checkpoint.taking;
        self.held = checkpoint.held;
        self.last = checkpoint.last;
        self.mana_run = checkpoint.mana_run;
        self.passes = checkpoint.passes;
        self.batch = None;
        self.watch.clear();
        Ok(())
    }

    /// Registers a continuous effect that has no source and logs it.
    ///
    /// Spells and abilities create their effects when they resolve (`Effect::Continuous`); this is the hook tests
    /// use to prove buffs, debuffs, durations and layering. It belongs to the active player. A duration that follows
    /// the source (`WhileSourceOnBattlefield`) needs [`add_continuous_effect_from`](Engine::add_continuous_effect_from).
    pub fn add_continuous_effect(
        &mut self,
        selector: Selector,
        modification: Modification,
        duration: Duration,
    ) -> Result<Vec<Event>, EngineError> {
        self.register(None, selector, modification, duration)
    }

    /// Registers a continuous effect as if a spell or ability of the object `source` had created it, and logs it.
    pub fn add_continuous_effect_from(
        &mut self,
        source: ObjectId,
        selector: Selector,
        modification: Modification,
        duration: Duration,
    ) -> Result<Vec<Event>, EngineError> {
        let source = self
            .state
            .object(source)
            .map(GameObject::reference)
            .ok_or_else(|| EngineError::InvalidEvent(format!("{source:?} is not in the game")))?;
        self.register(Some(source), selector, modification, duration)
    }

    /// Registers a change to a rule of the game as if a spell or ability had made it, and logs it: the hook tests use to
    /// prove the rules and their durations. It belongs to the active player. A duration that follows the source
    /// (`WhileSourceOnBattlefield`) needs [`add_rule_from`](Engine::add_rule_from).
    pub fn add_rule(&mut self, rule: Rule, duration: Duration) -> Result<Vec<Event>, EngineError> {
        self.register_rule(None, rule, duration)
    }

    /// Registers a change to a rule of the game as if a spell or ability of the object `source` had made it, and logs it.
    pub fn add_rule_from(
        &mut self,
        source: ObjectId,
        rule: Rule,
        duration: Duration,
    ) -> Result<Vec<Event>, EngineError> {
        let source = self
            .state
            .object(source)
            .map(GameObject::reference)
            .ok_or_else(|| EngineError::InvalidEvent(format!("{source:?} is not in the game")))?;
        self.register_rule(Some(source), rule, duration)
    }

    fn register_rule(
        &mut self,
        source: Option<ObjectRef>,
        rule: Rule,
        duration: Duration,
    ) -> Result<Vec<Event>, EngineError> {
        if self.decision.is_none() {
            return Err(EngineError::NoDecision);
        }
        let controller = source
            .and_then(|source| self.state.object(source.id))
            .map_or_else(
                || self.state.active_or_next(),
                |object| controller_of_object(&self.state, object),
            );
        let effect = RuleEffect {
            id: EffectId(self.state.next_effect),
            rule,
            duration,
            source,
            controller,
            turn: self.state.turn().number(),
        };
        let checkpoint = self.checkpoint();
        self.pending = None;
        let result = self
            .commit(vec![Event::RuleCreated {
                effect: effect.into(),
            }])
            .and_then(|()| self.advance());
        self.finish(checkpoint, result)
    }

    fn register(
        &mut self,
        source: Option<ObjectRef>,
        selector: Selector,
        modification: Modification,
        duration: Duration,
    ) -> Result<Vec<Event>, EngineError> {
        if self.decision.is_none() {
            return Err(EngineError::NoDecision);
        }
        let controller = source
            .and_then(|source| self.state.object(source.id))
            .map_or_else(
                || self.state.active_or_next(),
                |object| controller_of_object(&self.state, object),
            );
        let mut effect = ContinuousEffect::new(
            EffectId(self.state.next_effect),
            selector,
            modification,
            duration,
            self.state.next_timestamp,
        )
        .begun(controller, self.state.turn().number());
        if let Some(source) = source {
            effect = effect.from_source(source);
        }
        let checkpoint = self.checkpoint();
        self.pending = None;
        let result = self
            .commit(vec![Event::EffectCreated {
                effect: effect.into(),
            }])
            .and_then(|()| self.advance());
        self.finish(checkpoint, result)
    }

    /// Begins the special action `special` of `player` for `object`: its payment is decided next.
    #[allow(clippy::unnecessary_wraps)] // an arm of `run` each, which answers with a result
    fn special(
        &mut self,
        player: PlayerId,
        object: ObjectId,
        special: Special,
    ) -> Result<(), EngineError> {
        self.pending = Some(Pending::special(player, object, special));
        Ok(())
    }

    fn run(&mut self, outcome: Outcome, player: PlayerId) -> Result<(), EngineError> {
        match outcome {
            Outcome::Events(events) if self.held.is_some() => self.answer_held(events),
            // The payment of an announcement a manual action touched: its other costs may no longer apply.
            Outcome::Events(events)
                if self.pending.as_ref().is_some_and(|p| p.touched)
                    && !applies(&self.state, &events) =>
            {
                self.drop_pending()
            }
            Outcome::Events(events) => {
                let events = noted(self.pending.take(), events);
                self.commit(events)
            }
            Outcome::BeginCast(spell) => {
                self.pending = Some(Pending::new(player, What::Spell(spell)));
                Ok(())
            }
            Outcome::BeginAttack(declaring, attackers, extras) => {
                self.pending = Some(Pending::new(declaring, What::Attack(attackers, extras)));
                Ok(())
            }
            Outcome::BeginBlock(blocks, declaring) => {
                self.pending = Some(Pending::new(declaring, What::Block(blocks)));
                Ok(())
            }
            Outcome::BeginActivation(ability) => {
                self.pending = Some(Pending::new(player, What::Ability(ability)));
                Ok(())
            }
            Outcome::BeginSuspend(card) => {
                self.pending = Some(Pending::special(player, card, Special::Suspend));
                Ok(())
            }
            Outcome::BeginForetell(card) => {
                self.pending = Some(Pending::special(player, card, Special::Foretell));
                Ok(())
            }
            Outcome::BeginPlot(card) => {
                self.pending = Some(Pending::special(player, card, Special::Plot));
                Ok(())
            }
            Outcome::BeginCompanion(card) => {
                self.pending = Some(Pending::special(player, card, Special::Companion));
                Ok(())
            }
            Outcome::BeginTurnUp(card) => {
                self.pending = Some(Pending::special(player, card, Special::TurnFaceUp));
                Ok(())
            }
            Outcome::BeginUnlock(card, door) => {
                self.pending = Some(Pending::special(player, card, Special::Unlock(door)));
                Ok(())
            }
            Outcome::BeginEndEffect(object, id) => {
                self.special(player, object, Special::EndEffect(id))
            }
            Outcome::R114BeginPayToDo(object, id) => {
                self.special(player, object, Special::R114PayToDo(id))
            }
            Outcome::BeginLand(land, face) => self.special(player, land, Special::PlayLand(face)),
            Outcome::BeginIgnore(object) => self.special(player, object, Special::IgnoreEffect),
            Outcome::BeginPrepared(permanent) => {
                let (event, copy) = prepared::copy_of(&self.state, player, permanent)
                    .ok_or_else(|| EngineError::InvalidEvent("no prepared spell to cast".into()))?;
                self.pending = None;
                self.commit(vec![event])?;
                self.pending = Some(Pending::new(player, What::Spell(copy)));
                Ok(())
            }
            Outcome::Modes(modes) => self.announced(Answered::Modes(modes)),
            Outcome::Way(pick) => self.announced(Answered::Way(pick)),
            Outcome::Targets(targets) => self.targets_announced(Answered::Targets(targets)),
            Outcome::Shares(shares) => self.targets_announced(Answered::Shares(shares)),
            Outcome::Number(number) => self.announced(Answered::Number(number)),
            Outcome::Costs(costs) => self.announced(Answered::Costs(costs)),
            Outcome::Cards(cards) => self.announced(Answered::Cards(cards)),
            Outcome::Division(shares) => self.announced(Answered::Division(shares)),
            Outcome::Counters(taken) => self.announced(Answered::Counters(taken)),
            Outcome::Assisted(events) => self.announced(Answered::Assisted(events)),
            Outcome::PauseFor(ability) => {
                self.pause_for(player, ability);
                Ok(())
            }
            // The announcement stands at that step already (`apply_to`): its question is asked again.
            Outcome::StepBack(_) => Ok(()),
            Outcome::CancelCast => {
                self.pending = None;
                Ok(())
            }
            Outcome::DropTrigger => match self.pending.take() {
                Some(Pending {
                    what: What::Trigger(waiting),
                    ..
                }) => self.commit(vec![triggers::removing(&waiting)]),
                other => {
                    self.pending = other;
                    Err(EngineError::InvalidEvent(
                        "no triggered ability is being put on the stack".into(),
                    ))
                }
            },
        }
    }

    /// Begins `pending` as if the player had chosen it, to try an announcement a card cannot ask for yet.
    #[cfg(test)]
    pub(crate) fn begin(&mut self, pending: Pending) -> Result<(), EngineError> {
        self.pending = Some(pending);
        self.advance()
    }

    /// Hands the targets chosen to the announcement, with the log note when a boss's side leaves the hero it eyes.
    fn targets_announced(&mut self, answered: Answered) -> Result<(), EngineError> {
        let targets: Vec<Target> = match &answered {
            Answered::Targets(targets) => targets.clone(),
            Answered::Shares(shares) => shares.iter().map(|(target, _)| *target).collect(),
            _ => Vec::new(),
        };
        let note = self.decision.as_ref().and_then(|decision| {
            crate::spotlight_aim::target_note(&self.state, decision, &targets)
        });
        self.announced(answered)?;
        if let Some(pending) = self.pending.as_mut() {
            pending.note_aim(note);
        }
        Ok(())
    }

    /// Hands the answer to a question of the announcement to the cast or activation that asked it.
    fn announced(&mut self, answered: Answered) -> Result<(), EngineError> {
        match &mut self.pending {
            Some(pending) => pending.accept(answered),
            None => Err(EngineError::InvalidEvent(
                "an announcement was answered with nothing announced".into(),
            )),
        }
    }

    /// Passes the events through the replacement step and commits what comes out. When the step has a question, the
    /// batch is held and the question is the decision; the answer reruns the step (`answer_held`).
    fn commit(&mut self, mut events: Vec<Event>) -> Result<(), EngineError> {
        // Nothing replaces, forbids or triggers on a player passing priority.
        if let [event @ Event::PriorityPassed { .. }] = events.as_slice() {
            self.held = None;
            apply_event(&mut self.state, event)?;
            self.events.extend(events);
            return Ok(());
        }
        let phasing = crate::steps::until_phased(&self.state, &events);
        if phasing > 0 && phasing < events.len() {
            let untapping = events.split_off(phasing);
            self.replace_and_commit(events, Vec::new())?;
            events = untapping;
        }
        self.replace_and_commit(events, Vec::new())
    }

    fn replace_and_commit(
        &mut self,
        events: Vec<Event>,
        journal: Vec<(PlayerId, Choice)>,
    ) -> Result<(), EngineError> {
        let process = || replace::process(&self.state, events, &journal);
        let playout = self.reading.is_some();
        match if playout {
            crate::priority::as_playout(process)
        } else {
            process()
        }? {
            Processed::Events(events) => {
                self.held = None;
                let events = crate::r304b_lost_priority::r304b_passed_on(&self.state, events);
                self.fold_and_log(crate::tokens::without_departed_tokens(events))
            }
            Processed::Ask {
                mut decision,
                first,
                proposed,
                about,
            } => {
                self.fold_and_log(first)?;
                // What each choice comes to is for a person to read: a playout is asked without it.
                if let DecisionKind::ChooseReplacement(options) = &mut decision.kind
                    && !playout
                {
                    crate::replace_results::fill(
                        &self.state,
                        (&proposed, &about),
                        &journal,
                        decision.player,
                        options,
                    );
                }
                self.held = Some(Held { proposed, journal });
                self.set_decision(Some(*decision));
                Ok(())
            }
        }
    }

    /// Takes the answer to a question of the replacement step and reruns the step with it.
    fn answer_held(&mut self, answers: Vec<Event>) -> Result<(), EngineError> {
        let Some(Held {
            proposed,
            mut journal,
        }) = self.held.take()
        else {
            return Err(EngineError::NoDecision);
        };
        for answer in answers {
            if let Event::ChoiceMade { player, choice } = answer {
                journal.push((player, choice));
            }
        }
        self.replace_and_commit(proposed, journal)
    }

    /// Folds and logs the events, then the triggered abilities they set off (CR 603.2): those are found by comparing
    /// the state before the events with the state after, and their own events follow in the log.
    fn fold_and_log(&mut self, events: Vec<Event>) -> Result<(), EngineError> {
        for batch in crate::resolve::rul5_one_by_one(&self.state, events) {
            self.fold_batch(batch)?;
        }
        if self.events.recent() > crate::bound::MAX_EVENTS_AT_ONCE {
            return Err(EngineError::TooLong(self.events.recent()));
        }
        Ok(())
    }

    /// Folds and logs one batch of events with what it sets off.
    fn fold_batch(&mut self, events: Vec<Event>) -> Result<(), EngineError> {
        // The steps of a `Together` batch are folded one by one and judged once, after the last (CR 603.2c, 603.10a).
        let was_open = crate::resolve::together_open(&self.state);
        if was_open && self.batch.is_none() {
            self.batch = Some(self.recover_batch()?);
        }
        let open = self.ends_open(&events, was_open);
        if open && !was_open {
            self.batch = Some((self.events.len(), self.state.twin()));
        }
        // A batch that brings in the first thing that can trigger (a token, a granted ability) is watched too.
        let watching = self.state.watches() || triggers::introduces(&events);
        let looks_back = watching
            && !open
            && !was_open
            && (triggers::needs_before(&events)
                || crate::r281_mana_at_priority::first_mana(&self.state, &events)
                || crate::rules::may_use_once_permission(&self.state, &events));
        let before = looks_back.then(|| self.state.twin());
        let graves = crate::ce8_graves::lie(match &self.batch {
            Some((_, before)) => before,
            None => &self.state,
        });
        let start = self.events.len();
        let mut fresh = crate::batch_ids::FreshIds::default();
        for event in events {
            let event = fresh.renamed(&self.state, &event).unwrap_or(event);
            apply_event(&mut self.state, &event)?;
            self.events.push(event);
        }
        if open {
            return Ok(());
        }
        // The tenth permanent gives the blessing at once, the third of a story its story, before what triggers on its arrival is judged (CR 702.131c).
        for event in crate::citys_blessing::arrivals(&self.state, self.events.since(start)) {
            apply_event(&mut self.state, &event)?;
            self.events.push(event);
        }
        let (mut scanned, mut before, watching) = match self.batch.take() {
            Some((from, state)) => (
                from,
                Some(state),
                self.state.watches() || triggers::introduces(self.events.since(from)),
            ),
            None => (start, before, watching),
        };
        if let Some(event) = crate::rul5_world::together(&self.state, self.events.since(scanned)) {
            apply_event(&mut self.state, &event)?;
            self.events.push(event);
        }
        if let Some(before) = graves {
            for event in crate::ce8_graves::together(&self.state, &before) {
                apply_event(&mut self.state, &event)?;
                self.events.push(event);
            }
        }
        if !watching {
            return Ok(());
        }
        // A by-hand line is due as its event happens, before the abilities that trigger on the same events.
        for line in triggers::due(
            before.as_ref().unwrap_or(&self.state),
            self.events.since(scanned),
            &self.state,
        ) {
            let event = Event::ByHandDue(Box::new(line));
            apply_event(&mut self.state, &event)?;
            self.events.push(event);
        }
        // The abilities found are events too, and an ability may trigger on one ("whenever an ability triggers"): the
        // events they add are read again, down a chain that ends when nothing more triggers or at `MAX_TRIGGER_CHAIN`.
        for _ in 0..MAX_TRIGGER_CHAIN {
            let triggered = triggers::detect(
                before.as_ref().unwrap_or(&self.state),
                self.events.since(scanned),
                &self.state,
            );
            if triggered.is_empty() {
                break;
            }
            scanned = self.events.len();
            before = None;
            self.log_triggered(triggered)?;
        }
        // A state that is true within a resolution triggers there: it may have passed when the resolution ends (CR 603.8).
        if self.state.resolving().is_some() {
            self.log_triggered(triggers::state_triggers(&self.state))?;
        }
        Ok(())
    }

    /// Folds and logs that each of these abilities has triggered.
    fn log_triggered(&mut self, triggered: Vec<triggers::Triggered>) -> Result<(), EngineError> {
        for trigger in triggered {
            let event = Event::AbilityTriggered(Box::new(trigger));
            apply_event(&mut self.state, &event)?;
            self.events.push(event);
        }
        Ok(())
    }

    /// Whether the resolution stands inside a `Together` batch after `events`, given whether it did before them.
    fn ends_open(&self, events: &[Event], mut open: bool) -> bool {
        for event in events {
            match event {
                Event::StepDone { position, .. } => {
                    open = crate::resolve::together_at(&self.state, position);
                }
                Event::ResolutionEnded { .. } => open = false,
                _ => {}
            }
        }
        open
    }

    /// The open batch of an engine rebuilt from the log: it begins after the last step outside it, and the state before
    /// it is the replay of the log up to there.
    fn recover_batch(&self) -> Result<(usize, GameState), EngineError> {
        let start = self
            .events
            .iter()
            .rev()
            .position(|event| match event {
                Event::ResolutionBegan { .. } => true,
                Event::StepDone { position, .. } => {
                    !crate::resolve::together_at(&self.state, position)
                }
                _ => false,
            })
            .map_or(0, |after| self.events.len() - after);
        Ok((start, replay_all(&self.setup, self.events.before(start))?))
    }

    /// Runs the game until a decision is needed or the game ends, leaving to the table what cannot be run
    /// ([`Engine::set_fail_soft`]).
    fn advance(&mut self) -> Result<(), EngineError> {
        for _ in 0..give_up::MAX_GIVEN_UP {
            let Err((mark, trigger, error)) = self.advance_steps() else {
                return Ok(());
            };
            self.give_up(mark, trigger.as_deref(), error)?;
        }
        self.advance_steps().map_err(|(_, _, error)| error)
    }

    /// The steps of [`advance`](Engine::advance); a failure says where the log stood before the step that failed and which
    /// triggered ability it was putting on the stack.
    fn advance_steps(&mut self) -> Result<(), give_up::Failure> {
        let (mut idle, mut resolving) = (0, 0);
        while resolving < MAX_INTERNAL_STEPS {
            mtg_core::halt::check();
            // The checks between two steps look at every permanent.
            mtg_core::halt::spend_on(self.state.zone(crate::zones::Zone::Battlefield).len() / 8);
            if self.outgrown() {
                self.set_decision(None);
                return Ok(());
            }
            let mark = self.events.len();
            let trigger = self.trigger_being_put();
            match self.advance_step() {
                Ok(true) => return Ok(()),
                Ok(false) if self.events.len() > mark => idle = 0,
                Ok(false) => {
                    idle += 1;
                    if idle == MAX_IDLE_STEPS {
                        return Err((mark, trigger, EngineError::Stalled(idle)));
                    }
                }
                Err(error) => return Err((mark, trigger, error)),
            }
            resolving = if self.state.resolving().is_some() {
                resolving + 1
            } else {
                0
            };
        }
        Err((
            self.events.len(),
            None,
            EngineError::Stalled(MAX_INTERNAL_STEPS),
        ))
    }

    /// One step towards the next decision; true once a decision is asked or the game is over.
    fn advance_step(&mut self) -> Result<bool, EngineError> {
        // A batch waits for the answer to a question of the replacement step: that question is the decision.
        if self.held.is_some() {
            return Ok(true);
        }
        if let Some(pending) = self.pending.as_mut() {
            pending.settle(&self.state);
            let touched = pending.touched;
            match announce(&self.state, pending) {
                Next::Ask(decision) => {
                    self.set_decision(Some(decision));
                    return Ok(true);
                }
                // A manual action may have left a cost that no longer applies (a source tapped, a card gone).
                Next::Commit(events) if touched && !applies(&self.state, &events) => {
                    self.drop_pending()?;
                }
                Next::Commit(events) => {
                    let events = noted(self.pending.take(), events);
                    self.commit(events)?;
                }
                Next::Drop => self.drop_pending()?,
            }
            return Ok(false);
        }
        // The mana ability activated during a payment has resolved: the payment is asked again (CR 601.2g).
        if self.state.resolving().is_none()
            && let Some(paused) = self.paused.take()
        {
            self.pending = Some(*paused);
            return Ok(false);
        }
        let progress = if self.unread() {
            crate::priority::as_shortcut(|| next(&self.state))
        } else if self.reading.is_some() {
            crate::priority::as_playout(|| next(&self.state))
        } else {
            next(&self.state)
        };
        match progress {
            Progress::Decide(decision) => {
                self.set_decision(Some(decision));
                return Ok(true);
            }
            Progress::Done => {
                self.set_decision(None);
                return Ok(true);
            }
            Progress::Put(pending) => self.pending = Some(*pending),
            Progress::Events(events) => {
                let losing = crate::sba::clteam_losing(&events);
                self.commit(events)?;
                if self.clteam_lost_again(&losing)? {
                    return Ok(true);
                }
            }
            // The answers a step took before a manual action may no longer fit: the step is asked again.
            Progress::Fail(_) if self.manual_in_step() => self.ask_step_again()?,
            Progress::Fail(error) => return Err(error),
        }
        Ok(false)
    }

    /// Sets the payment under way aside and begins `player`'s activation of the mana ability `ability` (CR 601.2g); the
    /// card of a cast set aside is kept from the ability's cost.
    fn pause_for(&mut self, player: PlayerId, ability: crate::abilities::AbilityRef) {
        self.paused = self.pending.take().map(Box::new);
        let aside = match self.paused.as_deref().map(|paused| &paused.what) {
            Some(What::Spell(card)) => Some(*card),
            _ => None,
        };
        let mut activation = Pending::new(player, What::Ability(ability));
        activation.aside = aside;
        self.pending = Some(activation);
    }

    /// Rewinds the announcement under way: nothing it chose is paid or kept. A cast the resolution of another spell or
    /// ability began that cannot go on tells it so (CR 608.2g); one the player began at priority logs why it was taken
    /// back, so the player is told.
    fn drop_pending(&mut self) -> Result<(), EngineError> {
        let Some(pending) = self.pending.take() else {
            return Ok(());
        };
        let player = pending.player;
        let object = match (&pending.what, pending.granted) {
            (_, Some(_)) => {
                return self.commit(vec![Event::ChoiceMade {
                    player,
                    choice: Choice::YesNo(false),
                }]);
            }
            (What::Spell(card), None) => *card,
            (What::Ability(ability), None) => ability.object,
            (What::Trigger(_) | What::Attack(..) | What::Block(_), None) => return Ok(()),
        };
        let reason = pending.done.rewound.unwrap_or(Unplayable::Restricted);
        // The detail the step gave, else the target that had no legal choice, read as the announcement read it, else
        // the host an Aura, bestowed or mutating spell lacks.
        let why = pending.done.rewound_why.clone().or_else(|| {
            (reason == Unplayable::Targets)
                .then(|| {
                    let rules = match &pending.what {
                        What::Spell(card) => crate::resolve::spell_ability(&self.state, *card)
                            .map(|(_, rules)| rules),
                        What::Ability(address) => {
                            crate::ability_reader::ability(&self.state, *address)
                        }
                        _ => None,
                    };
                    rules
                        .and_then(|rules| crate::why::target(&self.state, player, object, &rules))
                        .or_else(|| match pending.what {
                            What::Spell(card) => {
                                crate::why::host(&self.state, player, card, pending.choices.way)
                            }
                            _ => None,
                        })
                })
                .flatten()
        });
        self.commit(vec![Event::AnnouncementRewound {
            player,
            object,
            reason,
            why,
            activated: matches!(pending.what, What::Ability(_)),
        }])
    }

    /// Whether the resolution step under way has taken answers and a manual action came since it began: read from the
    /// log, so an engine resumed from it decides the same.
    fn manual_in_step(&self) -> bool {
        self.state
            .resolving()
            .is_some_and(|resolving| !resolving.journal().is_empty())
            && self
                .events
                .iter()
                .rev()
                .take_while(|event| {
                    !matches!(
                        event,
                        Event::StepDone { .. } | Event::ResolutionBegan { .. }
                    )
                })
                .any(|event| {
                    matches!(
                        event,
                        Event::ManualAction { .. } | Event::ManualRolled { .. }
                    )
                })
    }

    /// Clears the answers of the resolution step under way, which stays where it is, so its questions are asked again
    /// with the candidates of the state now.
    fn ask_step_again(&mut self) -> Result<(), EngineError> {
        let position = self
            .state
            .resolving()
            .map_or_default(|resolving| resolving.r115_step_position().to_vec());
        self.commit(vec![Event::StepDone {
            branch: None,
            position,
            bound: Vec::new(),
            snapshots: Vec::new(),
            amounts: Vec::new(),
        }])
    }

    /// The events since `checkpoint` on success; on failure the step is undone so it never half-applies.
    fn finish(
        &mut self,
        checkpoint: Checkpoint,
        result: Result<(), EngineError>,
    ) -> Result<Vec<Event>, EngineError> {
        let mark = checkpoint.mark;
        match result {
            Ok(()) => Ok(self.events.since(mark).to_vec()),
            Err(error) => {
                // A prefix that already folded once cannot fail to replay; if it somehow does, the original error is the useful one.
                let _ = self.restore(checkpoint);
                Err(error)
            }
        }
    }
}
