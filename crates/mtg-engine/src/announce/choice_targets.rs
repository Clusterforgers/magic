//! A mode, a way or an optional cost asked with the targets each choice leads to (`Then::Choices`): the player names the
//! target and the choice at once, and the engine still takes the choice first (CR 601.2b, 601.2c).

use super::{Answered, Next, Pending, announce};
use crate::choose::{ChoiceTargets, CostsChoice, ModeChoice, OptionChoice, TargetOptions};
use crate::decision::{Answer, DecisionKind};
use crate::state::GameState;

/// The most choices whose targets are looked up.
const MOST: usize = 8;
/// The most optional costs of which every set is looked up.
const MOST_COSTS: usize = 2;

impl Pending {
    /// The target each choice offered by `asked` leads to at once, for the choices that ask for one; empty where a choice
    /// leads to any other question than one target or the payment.
    pub(crate) fn targets_of_choices(
        &self,
        state: &GameState,
        asked: &DecisionKind,
    ) -> Vec<ChoiceTargets> {
        let choices: Vec<(Answer, Answered)> = match asked {
            DecisionKind::ChooseMode(options)
                if options.max == 1 && options.modes.iter().all(|mode| mode.weight.is_none()) =>
            {
                let mode = |index: usize| {
                    let one = vec![index];
                    let answer = Answer::ChooseMode(ModeChoice::Modes(one.clone()));
                    (answer, Answered::Modes(one))
                };
                options.modes.iter().map(|one| mode(one.index)).collect()
            }
            DecisionKind::ChooseOption(options) => (0..options.options.len())
                .map(|index| {
                    let answer = Answer::ChooseOption(OptionChoice(index));
                    (answer, Answered::Way(index))
                })
                .collect(),
            DecisionKind::ChooseCosts(options) if options.optional.len() <= MOST_COSTS => {
                let count = options.optional.len();
                let may = |set: &Vec<usize>| options.without.is_none() || !set.is_empty();
                (0..1_usize << count)
                    .map(|bits| (0..count).filter(|at| bits >> at & 1 == 1).collect())
                    .filter(may)
                    .map(|set| {
                        let answer = Answer::ChooseCosts(CostsChoice::Costs(set.clone()));
                        (answer, Answered::Costs(set))
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        if choices.len() > MOST {
            return Vec::new();
        }
        let mut found = Vec::new();
        for (choice, answered) in choices {
            match self.targets_next(state, answered) {
                Some(Some(options)) => found.push(ChoiceTargets { choice, options }),
                Some(None) => {}
                // A target pressed could belong to this choice as well, and the table could not say so.
                None => return Vec::new(),
            }
        }
        found
    }

    /// The one target `answered` has the same player choose next, `Some(None)` where nothing but the payment follows;
    /// `None` where it leads to any other question.
    fn targets_next(&self, state: &GameState, answered: Answered) -> Option<Option<TargetOptions>> {
        let mut trial = self.clone();
        trial.accept(answered).ok()?;
        let decision = match announce(state, &mut trial) {
            Next::Ask(decision) => decision,
            Next::Commit(_) => return Some(None),
            Next::Drop => return None,
        };
        let options = match decision.kind {
            DecisionKind::PayMana(_) => return Some(None),
            DecisionKind::ChooseTargets(options) => options,
            _ => return None,
        };
        let alone = decision.player == self.player
            && options.min == 1
            && options.max == 1
            && options.paid.is_empty()
            && options.divide.is_none()
            && options.together.is_none()
            && options.total.is_none()
            && options.apart.is_empty()
            && trial.targets_after(state, &options).is_empty();
        alone.then_some(Some(options))
    }
}
