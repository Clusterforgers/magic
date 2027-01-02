//! The targets an X counts ("Exile X target creatures"), shown with the question for X: a player picks the targets and X
//! is how many there are. The one answer still announces X first and the targets after it (CR 601.2b, 601.2c), so the
//! announcement is the one of a player who gave both answers. The targets of several specifications ("destroy target
//! artifact and target enchantment") are chosen together the same way, each in its turn.

use super::{Answered, Next, Pending, Phase, announce, targets};
use crate::choose::{LaterTargets, NumberOptions, TargetOptions};
use crate::decision::DecisionKind;
use crate::state::GameState;

impl Pending {
    /// The targets of the specifications after the one asked for by `options`, which one answer may choose with them;
    /// empty where a choice hangs on an earlier one, an amount is shared or the targets of one are bound together.
    pub(crate) fn targets_after(
        &self,
        state: &GameState,
        options: &TargetOptions,
    ) -> Vec<LaterTargets> {
        let plain = options.divide.is_none()
            && options.together.is_none()
            && options.total.is_none()
            && options.ce7_why.is_none()
            && !options.keeps;
        if !plain || self.done.asked != Some(Phase::Targets) {
            return Vec::new();
        }
        self.read_as_announced(state, |ctx| targets::later(ctx, &self.choices, &self.done))
            .unwrap_or_default()
    }

    /// The targets that the X asked for by `options` counts, from the least X to the greatest; `None` unless every X asks
    /// next for exactly X targets among the same ones, so that the targets chosen say which X it is.
    pub(crate) fn targets_of_x(
        &self,
        state: &GameState,
        options: &NumberOptions,
    ) -> Option<TargetOptions> {
        let most = options.max?;
        let asked = |x: u32| {
            let mut trial = self.clone();
            trial.accept(Answered::Number(x)).ok()?;
            let Next::Ask(decision) = announce(state, &mut trial) else {
                return None;
            };
            match decision.kind {
                DecisionKind::ChooseTargets(targets)
                    if decision.player == self.player && targets.min == x && targets.max == x =>
                {
                    Some(targets)
                }
                _ => None,
            }
        };
        let whole = asked(most)?;
        let plain = whole.divide.is_none()
            && whole.together.is_none()
            && whole.total.is_none()
            && whole.apart.is_empty();
        // What a target must be reads X in one direction or not at all, so the two ends speak for the numbers between.
        let least = options.min.max(1);
        let same = options.except.is_empty()
            && (least == most || asked(least).is_some_and(|fewer| fewer.legal == whole.legal));
        // One target whatever X is ("X damage to any target") looks like X targets while X is 1 at most.
        let counted = || {
            let mut trial = self.clone();
            trial.accept(Answered::Number(0)).is_err()
                || !matches!(
                    announce(state, &mut trial),
                    Next::Ask(decision) if matches!(&decision.kind, DecisionKind::ChooseTargets(targets) if targets.max > 0)
                )
        };
        (plain && same && (most > 1 || counted())).then_some(TargetOptions {
            min: options.min,
            ..whole
        })
    }
}
