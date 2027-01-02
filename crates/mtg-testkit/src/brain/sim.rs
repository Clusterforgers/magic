//! The search a brain runs on clones of the engine: give an answer, play on to a horizon with quick answers for every
//! seat, and score the position the seat reaches with [`judged`].
//!
//! The seat's own questions on the way are answered by its quick heuristics (and, to the depth its settings allow, its
//! targets are searched too). Every other seat passes priority, attacks and blocks by what the battlefield shows, and
//! answers anything else from the question alone ([`RandomBot::choose`]), so no simulated answer reads a hidden card.
//! Cards a simulation draws stay unread: the evaluation counts hands, it never looks into them.

use std::time::{Duration, Instant};

use mtg_core::halt::{self, Halt};
use mtg_core::ids::PlayerId;
use mtg_engine::choose::{Target, TargetChoice};
use mtg_engine::decision::{Answer, DecisionKind, MulliganChoice, PayChoice, PriorityAction};
use mtg_engine::loops::LoopAnswer;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};

use super::aim;
use super::combat::{assign_damage, quick_attack, quick_blocks, safe_attack};
use super::deep::Deep;
use super::eval::{Place, Weights, judged};
use super::knobs::{Rule, follows};
use super::later;
use super::openings;
use super::seen::Seen;
use super::targets::{likely, rank_targets, target_answer, target_sets};
use super::threat;
use crate::bot::{RandomBot, apply_answer};
use crate::loop_answer::{Offers, SIMULATED_OFFERS};

/// The most answers one simulation gives before it is scored where it stands.
pub(crate) const SIM_STEPS: usize = 400;

/// The permanents a simulation may add to the battlefield before it is scored where it stands.
const CROWD: usize = 120;

/// Combat forecasts for each block declaration inside a simulation: fixed, so every candidate meets the same blocks.
const QUICK_FORECASTS: u32 = 30;

/// How much a brain may search for one decision, and how far ahead.
// Independent switches of one search.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Simulations per decision.
    pub sims: u32,
    /// Combat forecasts per block declaration.
    pub forecasts: u32,
    /// Targets tried for one target question.
    pub targets: usize,
    /// How many of its own target questions inside a simulation the seat searches rather than guesses.
    pub depth: u8,
    /// Whether attacks and blocks are chosen by simulating candidates (else read off the battlefield and the combat
    /// forecast).
    pub combat_search: bool,
    /// Whether they are so chosen among several opposing teams and in Two-Headed Giant, whatever `combat_search` says.
    pub melee: bool,
    /// Whether attacks and main-phase plays are played on through the next turn's combat.
    pub lookahead: bool,
    /// Whether the seat and the seats it simulates play carefully: attacks keep enough creatures home to survive the
    /// next attacks ([`super::combat::safe_attack`]), and instants wait for combat, a response or a target worth them
    /// ([`super::priority::plan_priority`]).
    pub careful: bool,
    /// Whether a main-phase play is judged with the best play that can follow it.
    pub sequences: bool,
    /// Whether every seat plays its lands and spells in simulations as the seat itself does.
    pub fair: bool,
    /// How the evaluation weighs the coming turn's attacks.
    pub weights: Weights,
    /// The information-set Monte Carlo search the decisions that matter go to, if any ([`Deep`]).
    pub deep: Option<Deep>,
    /// Worlds each decision that matters is searched in, one redeal of the hidden cards each, the answer most of them
    /// give winning; 1 searches the table as it is.
    pub votes: u32,
    /// A wall-clock cap per decision; `None` searches by count alone, so the answers replay with the seed.
    pub time: Option<Duration>,
    /// Whether the seat's own decisions first look for a forced win this turn ([`super::endgame::forced_win`]).
    pub endgame: bool,
}

impl Settings {
    /// Normal: heuristic combat, compared by playing it on among several opponents, and a shallow search of plays and
    /// targets with quick answers inside it, about 300 ms at most.
    pub const NORMAL: Settings = Settings {
        sims: 40,
        forecasts: 160,
        targets: 3,
        depth: 1,
        combat_search: false,
        melee: true,
        lookahead: false,
        careful: true,
        sequences: false,
        fair: false,
        weights: Weights::NORMAL,
        deep: None,
        votes: 1,
        time: Some(Duration::from_millis(300)),
        endgame: false,
    };

    /// The first Normal (heuristic combat, a shallow search of plays and targets, careless), kept as a fixed
    /// yardstick for measuring the levels.
    pub const BASELINE: Settings = Settings {
        sims: 40,
        forecasts: 160,
        targets: 3,
        depth: 1,
        combat_search: false,
        melee: false,
        lookahead: false,
        careful: false,
        sequences: false,
        fair: false,
        weights: Weights::NORMAL,
        deep: None,
        votes: 1,
        time: Some(Duration::from_millis(300)),
        endgame: false,
    };

    /// Hard: simulated attacks, blocks and main-phase plays through the next turn's combat in a world whose hidden
    /// cards are redealt, more candidates and searched targets inside simulations, then a light tree search over the
    /// decisions that matter ([`Deep::LIGHT`]), about 2 s at most.
    pub const HARD: Settings = Settings {
        sims: 160,
        forecasts: 500,
        targets: 6,
        depth: 2,
        combat_search: true,
        melee: true,
        lookahead: true,
        careful: true,
        sequences: true,
        fair: true,
        weights: Weights::NORMAL,
        deep: Some(Deep::LIGHT),
        votes: 1,
        time: Some(Duration::from_millis(1000)),
        endgame: true,
    };

    /// Very Hard: Hard with the full tree search over the decisions that matter (casts, attacks, blocks, targets) in
    /// worlds redealt from what the seat has seen ([`Deep::FULL`]), at most 4.5 s ([`super::clock::DECISION_CAP`]).
    pub const VERY_HARD: Settings = Settings {
        deep: Some(Deep::FULL),
        ..Settings::HARD
    };

    /// The fallback search of a play the full search ran out of time for: Normal's count of simulations to the
    /// settled stack, on [`QUICK_TIME`] when these settings are timed.
    #[must_use]
    pub const fn quick(self) -> Settings {
        Settings {
            time: match self.time {
                Some(_) => Some(QUICK_TIME),
                None => None,
            },
            weights: self.weights,
            careful: self.careful,
            fair: self.fair,
            deep: None,
            melee: false,
            ..Settings::NORMAL
        }
    }

    /// These settings without a clock: the answers depend on the seed alone.
    #[must_use]
    pub const fn untimed(mut self) -> Settings {
        self.time = None;
        if let Some(deep) = &mut self.deep {
            deep.time = None;
        }
        self
    }

    /// These settings without a clock, the tree search's clock turned into the work it buys at a live table
    /// ([`PACED_WORK`] answers a second, [`Deep::work`]): a simulator plays as a live table does, and its answers
    /// replay with the seed.
    #[must_use]
    pub fn paced(self) -> Settings {
        let mut paced = self.untimed();
        if let (Some(deep), Some(time)) = (&mut paced.deep, self.deep.and_then(|deep| deep.time)) {
            // In range: a clock of a few seconds at some thousand answers a second.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let work = (time.as_secs_f64() * PACED_WORK).round().max(1.0) as u32;
            deep.work = Some(work);
        }
        paced
    }
}

/// The answers the simulations of a search apply in one second of its clock in a Delves boss fight (about 1,300 on
/// small and crowded boards alike): what a paced search does in place of its clock ([`Settings::paced`]).
pub const PACED_WORK: f64 = 1300.0;

/// How far a simulation plays on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Horizon {
    /// Until the whole stack has resolved, a counter war included (or, on an empty stack, until priority comes back).
    Settle,
    /// Until the seat whose turn it is has priority again with something on the stack, or the stack has resolved.
    Reply,
    /// Until combat is over this turn.
    EndOfCombat,
    /// Until this turn is over, so effects that last until end of turn have ended.
    EndOfTurn,
    /// Until the combat of the next turn is over.
    NextTurn,
    /// Until the combat of the turn this many turns on is over (`Turns(1)` is [`Horizon::NextTurn`]).
    Turns(u32),
}

/// Where a simulation started.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Start {
    /// The turn number.
    turn: u32,
    /// Whose turn it was, and how many players were left.
    active: (PlayerId, usize),
    /// The permanents on the battlefield.
    crowd: usize,
}

impl Start {
    /// Where `engine` stands.
    pub(crate) fn of(engine: &Engine) -> Start {
        let state = engine.state();
        Start {
            turn: state.turn().number(),
            active: (state.turn().active(), state.alive_players().count()),
            crowd: state.zone(Zone::Battlefield).len(),
        }
    }
}

/// One simulated outcome: its score and a fingerprint of what lasts beyond the turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    /// The evaluation of the position reached.
    pub score: f64,
    /// [`durable`] of that position.
    pub lasting: u64,
    /// The seat's mana sources there: lands and permanents whose rules add mana.
    pub sources: usize,
}

/// The searcher of one decision: its seat, settings and what is left of its budget.
// Independent facts about one simulation.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug)]
pub struct Search {
    seat: PlayerId,
    settings: Settings,
    sims_left: u32,
    forecasts_left: u32,
    deadline: Option<Instant>,
    others: RandomBot,
    /// The key of the quick answers left to luck.
    seed: u64,
    /// Which roll of the dice the simulations play by ([`Search::roll`]).
    rolled: u64,
    /// Whether a quick answer was left to luck since [`Search::roll`].
    lucky: bool,
    /// How often each player was asked each kind of question left to luck in this simulation ([`Search::luck`]).
    asked: Vec<(PlayerId, std::mem::Discriminant<DecisionKind>, u64)>,
    /// Lands and spells each seat may still play by itself in the current simulation ([`ROLLOUT_PLAYS`]), by seat.
    plays_left: Vec<u32>,
    /// The turn `plays_left` was filled for: a new turn fills it again.
    plays_turn: u32,
    /// Whether main-phase plays in simulations are judged by casting each on a copy ([`Search::judged_play`]).
    judged: bool,
    /// Whether a judged play is being tried: its copy plays on with the plain rollout plays.
    judging: bool,
    /// Whether this simulation looked at the modes or extra costs of a play already: one question of each is enough.
    looked: bool,
    /// The rounds the seat runs of any loop the engine offers it; 0 for what the loop itself is worth.
    loops: u32,
}

/// Lands and permanent spells the seat plays by itself in one look-ahead simulation, its most expensive castable first.
const ROLLOUT_PLAYS: u32 = 6;

/// The clock of the fallback search ([`Settings::quick`]).
pub const QUICK_TIME: Duration = Duration::from_millis(250);

/// How far past its clock a step of a simulation may run before it is halted: one that ends within it is scored where it
/// stands, a longer one (thousands of permanents) tells nothing.
const STEP_OVER: Duration = Duration::from_millis(50);

/// Whether `step` comes after the combat damage of its turn.
pub fn after_combat(step: Step) -> bool {
    matches!(
        step,
        Step::EndCombat | Step::Main2 | Step::End | Step::Cleanup
    )
}

/// The substream of the quick answers left to luck.
const LUCK: u64 = 0x005E_A4C4;

impl Search {
    /// A search for `seat` with `settings`; `seed` keys the quick answers of the other seats.
    pub fn new(seat: PlayerId, settings: Settings, seed: u64) -> Search {
        Search {
            seat,
            settings,
            sims_left: settings.sims,
            forecasts_left: settings.forecasts,
            deadline: settings.time.map(|time| Instant::now() + time),
            others: RandomBot::new(seed, LUCK),
            seed,
            rolled: 0,
            lucky: false,
            asked: Vec::new(),
            plays_left: Vec::new(),
            plays_turn: 0,
            judged: false,
            judging: false,
            looked: false,
            loops: 0,
        }
    }

    /// From now on the seat runs each loop the engine offers it until it has what it wants of it, `rounds` times at most;
    /// with 0 as often as at any other time.
    pub const fn run_loops(&mut self, rounds: u32) {
        self.loops = rounds;
    }

    /// This search with main-phase plays in its simulations judged by casting them ([`Search::judged_play`]).
    #[must_use]
    pub const fn judged(mut self, judged: bool) -> Search {
        self.judged = judged;
        self
    }

    /// This search ending by `cap` at the latest, when it is timed (the decision cap, [`super::clock::cap`]).
    #[must_use]
    pub fn capped(mut self, cap: Instant) -> Search {
        self.deadline = self.deadline.map(|deadline| deadline.min(cap));
        self
    }

    /// The seat searched for.
    pub const fn seat(&self) -> PlayerId {
        self.seat
    }

    /// The settings searched with.
    pub const fn settings(&self) -> Settings {
        self.settings
    }

    /// Whether the seat's attacks and blocks are compared by playing them on.
    pub fn compares_fights(&self) -> bool {
        self.settings.combat_search || self.settings.melee && super::eval::in_a_melee()
    }

    /// Whether the clock has run out.
    fn late(&self) -> bool {
        self.deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
            || super::clock::stopped()
    }

    /// Whether another simulation may start.
    pub fn can_simulate(&self) -> bool {
        self.sims_left > 0 && !self.late()
    }

    /// The simulations left.
    pub const fn left(&self) -> u32 {
        self.sims_left
    }

    /// Takes `simulations` more from the budget, for one that was longer than others.
    pub const fn charge(&mut self, simulations: u32) {
        self.sims_left = self.sims_left.saturating_sub(simulations);
    }

    /// Takes one combat forecast from the budget; false once it is spent.
    pub fn take_forecast(&mut self) -> bool {
        if self.forecasts_left == 0 || self.late() {
            return false;
        }
        self.forecasts_left -= 1;
        true
    }

    /// The outcome of giving `answer` to the decision pending in `engine` and playing on to `horizon`, with the game
    /// where it stopped ([`Engine::read_all`] before its options are read); `None` when the budget is spent or the
    /// answer is refused.
    pub fn played(
        &mut self,
        engine: &Engine,
        answer: Answer,
        horizon: Horizon,
    ) -> Option<(Outcome, Box<Engine>)> {
        if !self.can_simulate() {
            return None;
        }
        let (mut outcome, after) = self.play_out(Box::new(engine.clone()), answer, horizon)?;
        if follows(Rule::Drawn) {
            let then = Seen::new(after.state(), self.seat);
            if then.over().is_none() {
                outcome.score +=
                    self.settings.weights.held * threat::average_draw(engine.state(), &then);
            }
        }
        Some((outcome, after))
    }

    /// [`Search::played`] on a game the search may use up, taking one simulation from the budget without checking it.
    pub fn play_out(
        &mut self,
        sim: impl Into<Box<Engine>>,
        answer: Answer,
        horizon: Horizon,
    ) -> Option<(Outcome, Box<Engine>)> {
        let sim = sim.into();
        self.sims_left = self.sims_left.saturating_sub(1);
        // A simulation that was ended by its clock may have left a play half judged.
        self.judging = false;
        let most = Halt::after(halt::spent() + super::clock::SIMULATION_WORK);
        let end = match self.deadline {
            Some(deadline) => most.and(&Halt::at(deadline + STEP_OVER)),
            None => most,
        };
        halt::caught(|| halt::until(end, || self.simulated(sim, answer, horizon))).flatten()
    }

    /// [`Search::play_out`] within its clock.
    fn simulated(
        &mut self,
        mut sim: Box<Engine>,
        answer: Answer,
        horizon: Horizon,
    ) -> Option<(Outcome, Box<Engine>)> {
        let decision = sim.decision()?.clone();
        super::tried::note(&decision, &answer);
        let start = Start::of(&sim);
        sim.set_reading(Some(self.reading(horizon)));
        apply_answer(&mut sim, &decision, answer).ok()?;
        self.asked.clear();
        self.looked = false;
        self.prime(&sim);
        self.settle(sim, start, horizon, 0)
    }

    /// The options a simulation to `horizon` looks at.
    fn reading(&self, horizon: Horizon) -> mtg_engine::Reading {
        // Without the rule a pass on an empty stack is played on from there.
        let settles = horizon != Horizon::Settle || follows(Rule::PassStands);
        let horizon = if settles { horizon } else { Horizon::EndOfTurn };
        let plays = self.settings.lookahead || self.settings.fair;
        super::reading::simulation(self.seat, horizon, plays)
    }

    /// Starts a simulation of `engine`: every seat that plays by itself may make its [`ROLLOUT_PLAYS`] again.
    pub fn prime(&mut self, engine: &Engine) {
        self.plays_turn = engine.state().turn().number();
        self.plays_left = engine
            .state()
            .players()
            .iter()
            .map(|player| {
                let own = player.id() == self.seat;
                if (own && self.settings.lookahead) || (!own && self.settings.fair) {
                    ROLLOUT_PLAYS
                } else {
                    0
                }
            })
            .collect();
    }

    /// The outcome of `answer` as [`Search::outcome`] gives it.
    pub fn outcome(
        &mut self,
        engine: &Engine,
        answer: Answer,
        horizon: Horizon,
    ) -> Option<Outcome> {
        self.played(engine, answer, horizon)
            .map(|(outcome, _)| outcome)
    }

    /// The best of `candidates` for the decision pending in `engine` by their outcomes at `horizon`, with its outcome;
    /// the first wins a tie. `None` when none could be simulated.
    pub fn best(
        &mut self,
        engine: &Engine,
        candidates: Vec<Answer>,
        horizon: Horizon,
    ) -> Option<(Answer, Outcome)> {
        let mut best: Option<(f64, Answer, Outcome)> = None;
        for candidate in candidates {
            let Some(mut played) = self.played(engine, candidate.clone(), horizon) else {
                continue;
            };
            let worth = played.0.score + openings::left_open(engine, &mut played.1, self.seat);
            if best.as_ref().is_none_or(|(held, _, _)| worth > *held) {
                best = Some((worth, candidate, played.0));
            }
        }
        best.map(|(_, answer, outcome)| (answer, outcome))
    }

    /// Plays `engine` on from `start` to `horizon` and scores where it stops.
    fn settle(
        &mut self,
        mut engine: Box<Engine>,
        start: Start,
        horizon: Horizon,
        depth: u8,
    ) -> Option<(Outcome, Box<Engine>)> {
        let mut offers = Offers::default();
        // Seats with plays of their own may make them whenever they are asked.
        let all_pass = !self.settings.lookahead && !self.settings.fair;
        let mut step = 0;
        while step < SIM_STEPS {
            let Some(decision) = engine.decision().cloned() else {
                break;
            };
            if engine.result().is_some() || reached(&engine, &decision, start, horizon, step) {
                break;
            }
            // A simulation cut by the clock is scored where it stands.
            if step > 0 && self.late() {
                break;
            }
            if all_pass && matches!(decision.kind, DecisionKind::Priority(_)) {
                let passed = engine.pass_round().ok()?;
                if passed > 0 {
                    step += passed;
                    continue;
                }
            }
            step += 1;
            if self.branches(&engine, &decision, depth) {
                return self.branch(&engine, &decision, start, horizon, depth);
            }
            if decision.player == self.seat
                && !self.looked
                && depth < self.settings.depth
                && self.can_simulate()
            {
                let answers = super::choices::looked(&engine, &decision);
                if !answers.is_empty() {
                    self.looked = true;
                    return self.each(&engine, &decision, answers, start, horizon, depth);
                }
            }
            let answer = offers
                .refused(&engine, &decision, SIMULATED_OFFERS)
                .unwrap_or_else(|| self.quick(&engine, &decision));
            if apply_answer(&mut engine, &decision, answer).is_err() {
                let fallback = minimal(&decision)?;
                apply_answer(&mut engine, &decision, fallback).ok()?;
            }
        }
        let outcome = self.stands(&engine);
        Some((outcome, engine))
    }

    /// Whether the seat's own target question `decision` is searched here: within the depth, with the budget, and with
    /// at least two targets to try.
    fn branches(&self, engine: &Engine, decision: &Decision, depth: u8) -> bool {
        let DecisionKind::ChooseTargets(options) = &decision.kind else {
            return false;
        };
        decision.player == self.seat
            && depth < self.settings.depth
            && self.can_simulate()
            && rank_targets(&Seen::new(engine.state(), self.seat), options).len() >= 2
    }

    /// The best outcome over the seat's likeliest targets at `decision` ([`Search::branches`]), each played on to the
    /// horizon; `None` when none could be played.
    fn branch(
        &mut self,
        engine: &Engine,
        decision: &Decision,
        start: Start,
        horizon: Horizon,
        depth: u8,
    ) -> Option<(Outcome, Box<Engine>)> {
        let DecisionKind::ChooseTargets(options) = &decision.kind else {
            return None;
        };
        let seen = Seen::new(engine.state(), self.seat);
        let answers = likely(&seen, options, self.settings.targets.max(2));
        self.each(engine, decision, answers, start, horizon, depth + 1)
    }

    /// The best outcome over `answers` to `decision`, each played on to the horizon at `depth`; `None` when none could be
    /// played.
    fn each(
        &mut self,
        engine: &Engine,
        decision: &Decision,
        answers: Vec<Answer>,
        start: Start,
        horizon: Horizon,
        depth: u8,
    ) -> Option<(Outcome, Box<Engine>)> {
        let mut best: Option<(f64, (Outcome, Box<Engine>))> = None;
        for answer in answers {
            if !self.can_simulate() {
                break;
            }
            self.sims_left -= 1;
            let mut sim = Box::new(engine.clone());
            if apply_answer(&mut sim, decision, answer).is_err() {
                continue;
            }
            let Some(mut played) = self.settle(sim, start, horizon, depth) else {
                continue;
            };
            let worth = played.0.score + openings::left_open(engine, &mut played.1, self.seat);
            if best.as_ref().is_none_or(|(held, _)| worth > *held) {
                best = Some((worth, played));
            }
        }
        best.map(|(_, played)| played)
    }

    /// Rolls the luck of the simulations from here on anew, as roll `roll` of this search; whether the ones since the
    /// last roll left anything to luck.
    pub fn roll(&mut self, roll: u64) -> bool {
        self.rolled = roll;
        std::mem::take(&mut self.lucky)
    }

    /// The outcome of leaving the game as `engine` has it.
    pub fn stands(&self, engine: &Engine) -> Outcome {
        let seen = Seen::new(engine.state(), self.seat);
        Outcome {
            score: judged(&seen, self.settings.weights, Place::Simulation),
            lasting: durable(engine, self.seat),
            sources: seen
                .bodies()
                .iter()
                .filter(|body| body.controller == self.seat && body.source)
                .count(),
        }
    }

    /// Readies the luck of the next quick answer: the same for the nth question of its kind to its player in every
    /// simulation of this search, so two plays are compared by what they do and not by the dice each of them met.
    fn luck(&mut self, decision: &Decision) {
        self.lucky = true;
        if !follows(Rule::SameLuck) {
            return;
        }
        let kind = std::mem::discriminant(&decision.kind);
        let known = self
            .asked
            .iter_mut()
            .find(|(player, asked, _)| *player == decision.player && *asked == kind);
        let nth = if let Some((_, _, times)) = known {
            *times += 1;
            *times
        } else {
            self.asked.push((decision.player, kind, 0));
            0
        };
        let seat = u64::try_from(decision.player.index()).unwrap_or(0);
        self.others.reseed(
            self.seed,
            LUCK ^ (nth << 32) ^ (self.rolled << 48) ^ (seat << 56),
        );
    }

    /// The quick answer of whoever is asked `decision` in a simulation.
    pub fn quick(&mut self, engine: &Engine, decision: &Decision) -> Answer {
        let player = decision.player;
        let own = player == self.seat;
        let turn = engine.state().turn().number();
        if turn != self.plays_turn {
            self.plays_turn = turn;
            for (at, left) in self.plays_left.iter_mut().enumerate() {
                let own = at == self.seat.index();
                if (own && self.settings.lookahead) || (!own && self.settings.fair) {
                    *left = ROLLOUT_PLAYS;
                }
            }
        }
        if let Some(no) = crate::loop_answer::declined(engine, decision) {
            return no;
        }
        match &decision.kind {
            DecisionKind::Loop(options) if own && self.loops > 0 && options.max > 0 => {
                let needed = super::wanted::rounds(engine.state(), player, options).max(1);
                Answer::Loop(LoopAnswer::Repeat(needed.min(self.loops).min(options.max)))
            }
            DecisionKind::Loop(options) => {
                crate::loop_answer::simulated(engine.state(), player, options)
            }
            DecisionKind::Priority(options)
                if self.plays_left.get(player.index()).is_some_and(|n| *n > 0) =>
            {
                let play = if self.judged && !self.judging {
                    self.judged_play(engine, options)
                } else {
                    rollout_play(engine, options)
                };
                if play != PriorityAction::Pass
                    && let Some(left) = self.plays_left.get_mut(player.index())
                {
                    *left -= 1;
                }
                Answer::Priority(play)
            }
            DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
            DecisionKind::Mulligan(_) => Answer::Mulligan(MulliganChoice::Keep),
            DecisionKind::PayMana(options) if options.auto_available => {
                Answer::PayMana(PayChoice::Auto)
            }
            DecisionKind::DeclareAttackers(options) => {
                let seen = Seen::new(engine.state(), player);
                Answer::DeclareAttackers(if self.settings.careful || self.settings.fair {
                    safe_attack(&seen, options)
                } else {
                    quick_attack(&seen, options)
                })
            }
            DecisionKind::DeclareBlockers(options) => {
                Answer::DeclareBlockers(quick_blocks(engine, player, options, QUICK_FORECASTS))
            }
            DecisionKind::AssignDamage(options) => {
                Answer::AssignDamage(assign_damage(&Seen::new(engine.state(), player), options))
            }
            DecisionKind::ChooseTargets(options) => {
                let seen = Seen::new(engine.state(), player);
                if options.max > 1
                    && follows(Rule::Sets)
                    && let Some(set) = target_sets(&seen, options).into_iter().next()
                {
                    return set;
                }
                let ranked = rank_targets(&seen, options);
                let wanted = options.min.max(1) as usize;
                target_answer(options, ranked.into_iter().take(wanted).collect())
            }
            _ if own || self.settings.fair || follows(Rule::Replies) => {
                self.luck(decision);
                super::choices::quick_choice(engine, decision, &mut self.others)
            }
            _ => {
                self.luck(decision);
                self.others.choose_in(decision, engine.state())
            }
        }
    }
}

/// The most spells a judged play casts on copies.
const JUDGED_CASTS: usize = 4;

/// What a judged cast must gain over keeping the card.
const JUDGED_MARGIN: f64 = 0.25;

impl Search {
    /// A seat's play in a simulation, judged as a good player plays: in its main phase on an empty stack a land, else
    /// each of its costliest castable spells (by name, at most [`JUDGED_CASTS`]) cast on a copy, the stack settled (the
    /// opponents' counters included) and the position scored for the caster; the best that beats keeping the cards by
    /// [`JUDGED_MARGIN`], else a loyalty ability ([`walker_play`]), else a pass. Other windows play as [`rollout_play`]
    /// does.
    fn judged_play(
        &mut self,
        engine: &Engine,
        options: &mtg_engine::decision::PriorityOptions,
    ) -> PriorityAction {
        let quick = rollout_play(engine, options);
        let Some(decision) = engine.decision() else {
            return quick;
        };
        let seat = decision.player;
        let state = engine.state();
        let main = matches!(state.turn().step(), Step::Main1 | Step::Main2)
            && state.is_active(seat)
            && state.stack().is_empty()
            && !engine.announcing();
        if !main || matches!(quick, PriorityAction::PlayLand(_)) {
            return quick;
        }
        let seen = Seen::new(state, seat);
        let mut casts: Vec<mtg_core::ids::ObjectId> = options.castable.clone();
        casts.sort_by_key(|id| (std::cmp::Reverse(seen.mana_value(*id)), *id));
        let mut names: Vec<String> = Vec::new();
        casts.retain(|id| {
            let name = seen.card(*id).map_or_default(|card| card.name.clone());
            if names.contains(&name) {
                false
            } else {
                names.push(name);
                true
            }
        });
        let bare = judged(&seen, self.settings.weights, Place::Simulation) + JUDGED_MARGIN;
        let saved = self.plays_left.clone();
        let turn = self.plays_turn;
        self.judging = true;
        let mut best: Option<(f64, PriorityAction)> = None;
        for id in casts.into_iter().take(JUDGED_CASTS) {
            if super::clock::stopped() {
                break;
            }
            let play = PriorityAction::CastSpell(id);
            let mut copy = engine.clone();
            copy.set_reading(Some(self.reading(Horizon::Settle)));
            if apply_answer(&mut copy, decision, Answer::Priority(play.clone())).is_err() {
                continue;
            }
            let start = Start::of(engine);
            let mut cut = false;
            let mut offers = Offers::default();
            for step in 1..SIM_STEPS {
                let Some(next) = copy.decision().cloned() else {
                    break;
                };
                if copy.result().is_some() || reached(&copy, &next, start, Horizon::Settle, step) {
                    break;
                }
                // A cast cut by the hard stop is not judged: its stack never settled.
                if super::clock::stopped() {
                    cut = true;
                    break;
                }
                let answer = offers
                    .refused(&copy, &next, SIMULATED_OFFERS)
                    .unwrap_or_else(|| self.quick(&copy, &next));
                if apply_answer(&mut copy, &next, answer).is_err() {
                    let Some(fallback) = minimal(&next) else {
                        break;
                    };
                    if apply_answer(&mut copy, &next, fallback).is_err() {
                        break;
                    }
                }
            }
            if cut {
                break;
            }
            let score = judged(
                &Seen::new(copy.state(), seat),
                self.settings.weights,
                Place::Simulation,
            );
            let bar = bare + aim::misaim_cost(&seen, &play);
            if score > bar && best.as_ref().is_none_or(|(held, _)| score > *held) {
                best = Some((score, play));
            }
        }
        self.judging = false;
        self.plays_left = saved;
        self.plays_turn = turn;
        best.map_or_else(|| walker_play(&seen, options), |(_, play)| play)
    }
}

/// A seat's own play in a look-ahead simulation: over an opposing spell a counterspell when the spell is worth it
/// ([`counter_reply`]); on an empty stack in its main phase a land, else its most expensive castable permanent or
/// sorcery spell, else a loyalty ability ([`walker_play`]); at an opponent's end step its most expensive castable
/// instant (removal, burn); else a pass.
fn rollout_play(
    engine: &Engine,
    options: &mtg_engine::decision::PriorityOptions,
) -> PriorityAction {
    let state = engine.state();
    let Some(seat) = engine.decision().map(|d| d.player) else {
        return PriorityAction::Pass;
    };
    if engine.announcing() {
        return PriorityAction::Pass;
    }
    let seen = Seen::new(state, seat);
    if let Some(top) = state.stack().last() {
        return counter_reply(&seen, *top, options);
    }
    let main = matches!(state.turn().step(), Step::Main1 | Step::Main2) && state.is_active(seat);
    let their_end = state.turn().step() == Step::End
        && seen
            .alive()
            .into_iter()
            .any(|player| seen.is_active(player) && !seen.is_teammate(player));
    if !main && !their_end {
        return PriorityAction::Pass;
    }
    if main && let Some(land) = options.playable_lands.first() {
        return PriorityAction::PlayLand(*land);
    }
    let mut casts: Vec<mtg_core::ids::ObjectId> = options
        .castable
        .iter()
        .copied()
        .filter(|id| {
            seen.chars(*id).is_some_and(|chars| {
                chars.types.contains(mtg_core::card::CardType::Instant) == their_end
            })
        })
        .collect();
    casts.sort_by_key(|id| (std::cmp::Reverse(seen.mana_value(*id)), *id));
    let cast = casts
        .into_iter()
        .map(PriorityAction::CastSpell)
        .find(|play| !aim::misaimed(&seen, play))
        .unwrap_or(PriorityAction::Pass);
    match cast {
        PriorityAction::Pass if main => walker_play(&seen, options),
        cast => cast,
    }
}

/// A loyalty ability of one of the seat's planeswalkers (the first offered, its first printed ability), else a pass:
/// the rollouts' walkers act every turn, so a walker is worth its abilities in every search.
pub(crate) fn walker_play(
    seen: &Seen<'_>,
    options: &mtg_engine::decision::PriorityOptions,
) -> PriorityAction {
    let mut abilities: Vec<_> = options
        .abilities
        .iter()
        .filter(|ability| {
            seen.controller(ability.object) == Some(seen.seat())
                && seen.chars(ability.object).is_some_and(|chars| {
                    chars.types.contains(mtg_core::card::CardType::Planeswalker)
                })
        })
        .collect();
    abilities.sort_by_key(|ability| (ability.object, ability.ability));
    abilities
        .into_iter()
        .map(|ability| PriorityAction::Activate(*ability))
        .find(|play| !aim::misaimed(seen, play))
        .unwrap_or(PriorityAction::Pass)
}

/// A seat's reply in a simulation to `top`, the object on top of the stack: a counterspell when it is an opposing
/// spell that threatens more than keeping the counter is worth ([`threat::spell_threat`], [`threat::hold_value`]),
/// else a pass.
fn counter_reply(
    seen: &Seen<'_>,
    top: mtg_core::ids::ObjectId,
    options: &mtg_engine::decision::PriorityOptions,
) -> PriorityAction {
    if seen
        .controller(top)
        .is_none_or(|player| seen.is_teammate(player))
    {
        return PriorityAction::Pass;
    }
    let Some(counter) = options.castable.iter().copied().find(|id| {
        seen.card(*id)
            .is_some_and(|card| threat::traits(card).counter)
    }) else {
        return PriorityAction::Pass;
    };
    if threat::spell_threat(seen, top) >= threat::hold_value(seen) {
        PriorityAction::CastSpell(counter)
    } else {
        PriorityAction::Pass
    }
}

/// Whether a simulation that started at `start` and has given `steps` answers has reached `horizon` at `decision`.
pub(crate) fn reached(
    engine: &Engine,
    decision: &Decision,
    start: Start,
    horizon: Horizon,
    steps: usize,
) -> bool {
    let state = engine.state();
    // Tokens that make tokens double with every trigger: what so many more are worth is known.
    if state.zone(Zone::Battlefield).len() > start.crowd + CROWD {
        return true;
    }
    let at_priority = matches!(decision.kind, DecisionKind::Priority(_)) && !engine.announcing();
    // The first question after the answer counts too: a pass on an empty stack leaves the table as it stands.
    let begun = steps > 0
        || (horizon == Horizon::Settle && follows(Rule::PassStands))
        || horizon == Horizon::Reply;
    if !begun || !at_priority {
        return false;
    }
    let turn = state.turn().number();
    let stack = state.stack().len();
    let (active, seats) = start.active;
    let last = |turns: u32| start.turn + turns + later::beyond(state, (start.turn, active, seats));
    match horizon {
        Horizon::Settle => turn != start.turn || stack == 0,
        Horizon::Reply => turn != start.turn || stack == 0 || decision.player == active,
        Horizon::EndOfCombat => {
            turn != start.turn || (stack == 0 && after_combat(state.turn().step()))
        }
        Horizon::EndOfTurn => turn != start.turn,
        Horizon::NextTurn => reached_turn(state, last(1), stack),
        Horizon::Turns(turns) => reached_turn(state, last(turns), stack),
    }
}

/// Whether `state` (with `stack` objects on the stack) is past the combat of turn `end`, with an empty stack: a search
/// never stops with a spell waiting to resolve (a quiescence rule).
fn reached_turn(state: &mtg_engine::state::GameState, end: u32, stack: usize) -> bool {
    let turn = state.turn().number();
    stack == 0 && (turn > end || (turn == end && after_combat(state.turn().step())))
}

/// The answer that decides least, when a quick answer was refused: a pass, the fewest targets, a keep; `None` for a
/// question with no such answer.
pub(crate) fn minimal(decision: &Decision) -> Option<Answer> {
    Some(match &decision.kind {
        DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
        DecisionKind::Mulligan(_) => Answer::Mulligan(MulliganChoice::Keep),
        DecisionKind::DeclareAttackers(options) => Answer::DeclareAttackers(options.legal_attack()),
        DecisionKind::DeclareBlockers(options) => Answer::DeclareBlockers(options.legal_blocks()),
        DecisionKind::PayMana(options) if options.can_cancel => Answer::PayMana(PayChoice::Cancel),
        DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
        DecisionKind::ChooseTargets(options) => {
            let picked: Vec<Target> = options
                .c10_dice_choosable()
                .iter()
                .copied()
                .take(options.min as usize)
                .collect();
            Answer::ChooseTargets(TargetChoice::Targets(picked))
        }
        _ => return None,
    })
}

/// A fingerprint of what outlasts the turn, read as `seat` sees it: life, poison, the counts of every hidden zone, the
/// seat's own hand and graveyard counted together (a card cast from hand into the graveyard changes nothing), the
/// other zones' counts, what waits for them, and every permanent with its controller,
/// counters and attachment. Pumps and other effects that end with the turn leave it as it was.
pub fn durable(engine: &Engine, seat: PlayerId) -> u64 {
    use std::hash::{Hash, Hasher};
    let state = engine.state();
    let mut hasher = mtg_engine::hash::StableHasher::default();
    for player in state.players() {
        let id = player.id();
        player.life().hash(&mut hasher);
        player.is_in_game().hash(&mut hasher);
        later::set_up(state, id).hash(&mut hasher);
        let hand = state.zone(Zone::Hand(id)).len();
        let grave = state.zone(Zone::Graveyard(id)).len();
        if id == seat {
            (hand + grave).hash(&mut hasher);
        } else {
            (hand, grave).hash(&mut hasher);
        }
        state.zone(Zone::Library(id)).len().hash(&mut hasher);
        state.zone(Zone::Command(id)).len().hash(&mut hasher);
        for (kind, count) in player.counters() {
            (format!("{kind:?}"), count).hash(&mut hasher);
        }
    }
    state.zone(Zone::Exile).len().hash(&mut hasher);
    for id in state.zone(Zone::Battlefield) {
        id.hash(&mut hasher);
        if let Some(object) = state.object(*id) {
            object.controller().hash(&mut hasher);
            if let Some(permanent) = object.permanent() {
                later::became(state, *id, seat).hash(&mut hasher);
                for (kind, count) in permanent.counters() {
                    (format!("{kind:?}"), count).hash(&mut hasher);
                }
                permanent
                    .attached_to()
                    .map(|attached| attached.id)
                    .hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}
