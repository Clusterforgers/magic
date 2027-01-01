//! The walk through every way on from a position that came back: it proves a mandatory loop whose rounds differ
//! (`loops/maze.rs`, CR 104.4b).

use std::collections::BTreeSet;

use mtg_core::ids::PlayerId;

use super::Engine;
use crate::choose::{TargetChoice, TargetOptions, sole_answer};
use crate::decision::{Answer, DecisionKind, PriorityAction};
use crate::loops::{glance, position};
use crate::state::Stage;

/// Answers a walk gives before it takes the ways on for endless and the game goes on.
const WALK: u32 = 4_000;

impl Engine {
    /// The cards of a mandatory loop no choice can leave, once the position where `holder` has priority came back in a
    /// long run of answers nobody could refuse and every way on from it leads back to positions already met.
    pub(super) fn closed_maze(&mut self, holder: PlayerId) -> Option<Vec<String>> {
        if !self.watch.maze.runs() || self.state.stack().is_empty() {
            return None;
        }
        // The whole position is read only of a point that looks like one before it: over a large table it costs more than
        // the answer, and most runs that are no loop change a life total or a zone with each answer.
        if !self.watch.maze.glimpse(glance(&self.state, holder))
            || !self.watch.maze.meet(position(&self.state, holder))
        {
            return None;
        }
        let cards = self.walk_maze(WALK);
        if cards.is_none() {
            self.watch.maze.open();
        }
        cards
    }

    /// Tries every way on in copies of the game, `left` answers at most; the names of the cards whose spells and
    /// abilities were on the stack when all of them are closed, `None` when one leads out: a player could act or choose
    /// something other than a target, the step or the game ended, or the walk grew too long.
    fn walk_maze(&self, mut left: u32) -> Option<Vec<String>> {
        let scope = |engine: &Engine| {
            let turn = engine.state.turn();
            (turn.number(), turn.step())
        };
        let mut start = self.clone();
        start.looping = true;
        let mut met = BTreeSet::new();
        let mut cards: Vec<String> = Vec::new();
        let mut open = vec![start];
        while let Some(mut engine) = open.pop() {
            if engine.state.stage() != Stage::Turns || scope(&engine) != scope(self) {
                return None;
            }
            if engine.at_priority() {
                engine.full_priority();
            }
            let decision = engine.decision.as_ref()?;
            let answers = match &decision.kind {
                DecisionKind::Priority(options) => {
                    if options.can_act || !engine.at_priority() || engine.state.stack().is_empty() {
                        return None;
                    }
                    if !met.insert(position(&engine.state, decision.player)) {
                        continue;
                    }
                    for (name, _) in crate::loops::stack_names(&engine.state) {
                        if !cards.contains(&name) {
                            cards.push(name);
                        }
                    }
                    vec![Answer::Priority(PriorityAction::Pass)]
                }
                DecisionKind::ChooseTargets(options) if one_of(options) => options
                    .legal
                    .iter()
                    .map(|target| Answer::ChooseTargets(TargetChoice::Targets(vec![*target])))
                    .collect(),
                _ => vec![sole_answer(&engine.state, decision)?],
            };
            left = left.checked_sub(u32::try_from(answers.len()).ok()?)?;
            // The last way on is walked by the engine at hand: a copy holds the whole log.
            let mut engine = Some(engine);
            let last = answers.len().saturating_sub(1);
            for (at, answer) in answers.into_iter().enumerate() {
                let taken = if at == last {
                    engine.take()
                } else {
                    engine.clone()
                };
                let mut next = taken?;
                next.apply(answer).ok()?;
                open.push(next);
            }
        }
        Some(cards)
    }

    /// Whether the engine waits on a player with priority and nothing half announced.
    fn at_priority(&self) -> bool {
        self.pending.is_none()
            && self.held.is_none()
            && (self.decision.as_ref())
                .is_some_and(|decision| matches!(decision.kind, DecisionKind::Priority(_)))
    }
}

/// Whether `options` ask for exactly one target that must be chosen, each legal one an answer of its own.
fn one_of(options: &TargetOptions) -> bool {
    options.min == 1
        && options.max == 1
        && !options.can_cancel
        && !options.keeps
        && !options.legal.is_empty()
}
