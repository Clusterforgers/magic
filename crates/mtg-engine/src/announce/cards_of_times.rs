//! The cards that pay a cost as often as it is paid ("you may sacrifice one or more creatures", "exile any number of blue
//! cards from your hand"), shown with the question for how often: a player picks the cards and the number is how many they
//! are. The one answer still announces the number first and then each card (CR 601.2b), so the announcement is the one of
//! a player who gave every answer.

use super::{Answered, Next, Pending, Phase, announce};
use crate::choose::{CardsOptions, NumberOptions};
use crate::decision::DecisionKind;
use crate::parts::{Part, Pick};
use crate::state::GameState;

/// The words for two cards as those for up to `most` of `offered`: "Sacrifice any number of creatures."
fn any_number(two: &str, most: usize, offered: usize) -> String {
    let count = if most >= offered {
        " any number of ".to_owned()
    } else {
        format!(" up to {most} ")
    };
    two.replacen(" 2 ", &count, 1)
}

impl Pending {
    /// The cards the number asked for by `options` counts, from none to the most; `None` unless each time the cost is
    /// paid takes exactly one of the same cards and nothing else, and no other cost is paid with cards.
    pub(crate) fn cards_of_times(
        &self,
        state: &GameState,
        options: &NumberOptions,
    ) -> Option<CardsOptions> {
        if self.done.asked != Some(Phase::Optional) || options.min > 0 {
            return None;
        }
        let most = usize::try_from(options.max?).ok()?;
        let (words, many) = self.card_paid_each_time(most)?;
        // What may be taken does not hang on how often the cost is paid: the two ends speak for the numbers between.
        let (from, source) = self.first_cards(state, 1, &words)?;
        if most > 1 && self.first_cards(state, most, &words)?.0 != from {
            return None;
        }
        Some(CardsOptions {
            one_per_name: false,
            source,
            min: 0,
            max: options.max?,
            text: any_number(&many, most, from.len()),
            from,
            can_cancel: options.can_cancel,
            total: None,
            groups: Vec::new(),
            kinds: Vec::new(),
            targeted: Box::default(),
        })
    }

    /// The words of the part that takes one card each time the cost is paid, and those of two cards ("Sacrifice 2
    /// creatures."), when the announcement pays `most` such parts and no other.
    fn card_paid_each_time(&self, most: usize) -> Option<(String, String)> {
        let needs = self.needs.as_ref()?;
        let index = needs.repeatable().nth(self.done.repeated?)?;
        let cost = needs.optional.get(index)?;
        if !cost.mana.symbols().is_empty() || cost.x > 0 {
            return None;
        }
        let [Part::Pick(pick)] = cost.parts.as_slice() else {
            return None;
        };
        let mut choices = self.choices.clone();
        choices
            .optional_costs
            .extend(std::iter::repeat_n(index, most));
        let parts = needs.cost_parts(&choices);
        let alone = needs.repeatable().count() == 1
            && parts.len() == most
            && parts.iter().all(|part| *part == cost.parts[0]);
        let two = Pick {
            count: 2,
            ..pick.clone()
        };
        (alone && pick.count == 1 && !pick.reads_x).then(|| (pick.text(), two.text()))
    }

    /// The cards the first of `times` payments chooses among, asked in `words`, or the ones taken without a question.
    fn first_cards(
        &self,
        state: &GameState,
        times: usize,
        words: &str,
    ) -> Option<(Vec<mtg_core::ids::ObjectId>, mtg_core::ids::ObjectId)> {
        let mut trial = self.clone();
        trial
            .accept(Answered::Number(u32::try_from(times).ok()?))
            .ok()?;
        let source = super::source_of(&self.what);
        let next = announce(state, &mut trial);
        let taken: Vec<_> = trial.choices.cost_picks().concat();
        match next {
            Next::Ask(decision) if taken.is_empty() => match decision.kind {
                DecisionKind::ChooseCards(asked)
                    if decision.player == self.player
                        && (asked.min, asked.max) == (1, 1)
                        && asked.total.is_none()
                        && asked.groups.is_empty()
                        && asked.text == words =>
                {
                    Some((asked.from, source))
                }
                _ => None,
            },
            _ => (taken.len() == times).then_some((taken, source)),
        }
    }
}
