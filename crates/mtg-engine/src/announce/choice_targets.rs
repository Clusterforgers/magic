//! A mode or a way asked with the targets each choice leads to (`Then::Choices`): the player names the target and the
//! choice at once, and the engine still takes the choice first (CR 601.2b, 601.2c). An optional cost stands alone: the same
//! targets are there with it and without it, so a press on one says nothing of the cost.

use super::{Answered, Next, Pending, announce};
use mtg_core::ids::ObjectId;

use crate::choose::{CardsOptions, ChoiceTargets, ModeChoice, OptionChoice, Target, TargetOptions};
use crate::decision::{Answer, DecisionKind};
use crate::state::GameState;

/// The most choices whose targets are looked up.
const MOST: usize = 8;
/// The most cards a cost may offer for its target to be asked with it.
const MOST_CARDS: usize = 16;

/// Whether `card` is one of the legal targets.
fn names(options: &TargetOptions, card: ObjectId) -> bool {
    (options.legal.iter()).any(|target| matches!(target, Target::Object(one) if one.id == card))
}

/// What follows an answer at once.
enum Following {
    /// One target, which may be a card the payment takes.
    Target(TargetOptions),
    /// Nothing but the payment.
    Payment,
    /// Any other question, or none.
    Other,
}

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
            _ => Vec::new(),
        };
        if choices.len() > MOST {
            return Vec::new();
        }
        let mut found = Vec::new();
        for (choice, answered) in choices {
            match self.targets_next(state, answered) {
                Following::Target(options)
                    if options.paid.iter().all(|card| !names(&options, *card)) =>
                {
                    found.push(ChoiceTargets { choice, options });
                }
                Following::Payment => {}
                // A target pressed could belong to this choice as well, and the table could not say so.
                Following::Target(_) | Following::Other => return Vec::new(),
            }
        }
        found
    }

    /// What `answered` has the same player choose next.
    fn targets_next(&self, state: &GameState, answered: Answered) -> Following {
        let mut trial = self.clone();
        if trial.accept(answered).is_err() {
            return Following::Other;
        }
        let decision = match announce(state, &mut trial) {
            Next::Ask(decision) => decision,
            Next::Commit(_) => return Following::Payment,
            Next::Drop => return Following::Other,
        };
        let options = match decision.kind {
            DecisionKind::PayMana(_) => return Following::Payment,
            DecisionKind::ChooseTargets(options) => options,
            _ => return Following::Other,
        };
        let alone = decision.player == self.player
            && options.min == 1
            && options.max == 1
            && options.divide.is_none()
            && options.together.is_none()
            && options.total.is_none()
            && options.apart.is_empty()
            && trial.targets_after(state, &options).is_empty();
        if alone {
            Following::Target(options)
        } else {
            Following::Other
        }
    }

    /// The target that follows the one card a cost takes (`options`), where the target is the same whichever card pays.
    /// A card may be both: it pays first, and `paid` then names every card that would be gone as its own target.
    pub(crate) fn target_after_card(
        &self,
        state: &GameState,
        options: &CardsOptions,
    ) -> Option<TargetOptions> {
        let one = options.min == 1
            && options.max == 1
            && (1..=MOST_CARDS).contains(&options.from.len())
            && options.targeted.is_empty();
        if !one {
            return None;
        }
        let mut found: Option<TargetOptions> = None;
        let mut gone = Vec::new();
        for card in &options.from {
            let Following::Target(mut next) =
                self.targets_next(state, Answered::Cards(vec![*card]))
            else {
                return None;
            };
            gone.append(&mut next.paid);
            if found.as_ref().is_some_and(|other| *other != next) {
                return None;
            }
            found = Some(next);
        }
        found.map(|mut next| {
            gone.retain(|card| names(&next, *card));
            next.paid = gone.into();
            next
        })
    }
}
