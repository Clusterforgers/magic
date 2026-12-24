//! The words of a question no spell or ability on the stack asks: what a card asks as it enters ("As ~ enters, choose a
//! color.") and what its additional cost takes ("As an additional cost to cast this spell, sacrifice a creature.").
//!
//! The rule is found among those of the card itself by the words of the question; with none that shares a word with it, or
//! two that do alike, the question stays without a text.

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::refs::Pred;
use mtg_cards::trigger::{ReplaceBy, ReplaceWhen};
use mtg_engine::DecisionKind;
use mtg_engine::choose::ChoiceOption;

use crate::wording_memo::rules_words_of;

/// When a card asks by a rule of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moment {
    /// While it is cast: its additional costs.
    Cast,
    /// While it enters the battlefield.
    Enters,
}

/// Words too common to tell two rules apart.
const COMMON: [&str; 9] = [
    "choose", "pay", "this", "that", "your", "with", "from", "cards", "card",
];

/// The rule of `card` that asks `kind` at `moment` in its words, `name` for `~`, and the bytes of the clause that asks.
pub(crate) fn asked_rule(
    card: &CardDefinition,
    kind: &DecisionKind,
    moment: Moment,
    name: &str,
) -> Option<(String, std::ops::Range<usize>)> {
    let asked = words_of(&question_text(kind)?);
    let mut found: Vec<(usize, String)> = card
        .rules
        .iter()
        .filter(|rules| asks_at(rules, moment))
        .filter_map(|rules| {
            let text = rules_words_of(rules)
                .map(|words| words.replace('~', name))
                .or_else(|| Some(card.printed_line(rules)?.text.clone()))?;
            let said = words_of(&text);
            Some((
                asked.iter().filter(|word| said.contains(word)).count(),
                text,
            ))
        })
        .collect();
    found.sort_by_key(|(shared, _)| std::cmp::Reverse(*shared));
    let next = found.get(1).map_or(0, |(shared, _)| *shared);
    let (shared, text) = found.into_iter().next()?;
    // As it enters a card has few rules that ask, so one alone needs no word in common; a cost is one of many.
    let sure = shared > next || (moment == Moment::Enters && shared == 0 && next == 0);
    if !sure || (moment == Moment::Cast && shared == 0) {
        return None;
    }
    let clause = clause(&text)?;
    Some((text, clause))
}

/// Whether `rules` asks at `moment` for its own card.
fn asks_at(rules: &Ability, moment: Moment) -> bool {
    match (moment, rules) {
        (Moment::Cast, Ability::AdditionalCost { .. }) => true,
        (
            Moment::Enters,
            Ability::Replacement {
                when: ReplaceWhen::Enters { what },
                by,
                ..
            },
        ) => {
            what.0.contains(&Pred::This)
                && !matches!(by, ReplaceBy::Tapped | ReplaceBy::WithCounters { .. })
        }
        _ => false,
    }
}

/// What `kind` says it asks for; `None` for a kind no such rule asks.
fn question_text(kind: &DecisionKind) -> Option<String> {
    Some(match kind {
        DecisionKind::ChooseOption(options) => {
            let kinds = options.options.iter().map(|option| match option {
                ChoiceOption::Label(label) => label.as_str(),
                _ => "",
            });
            std::iter::once(options.text.as_str())
                .chain(kinds)
                .collect::<Vec<_>>()
                .join(" ")
        }
        DecisionKind::YesNo(options) if !options.foreign => options.text.clone(),
        DecisionKind::ChooseCards(options) => options.text.clone(),
        DecisionKind::ChooseNumber(options) => options.text.clone(),
        DecisionKind::ChooseName(options) => options.text.clone(),
        _ => return None,
    })
}

/// The telling words of `text`, in lower case.
fn words_of(text: &str) -> Vec<String> {
    let mut words: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.len() > 2 || word.parse::<u32>().is_ok())
        .filter(|word| !COMMON.contains(word))
        .map(|word| word.trim_end_matches('s').to_owned())
        .collect();
    words.sort_unstable();
    words.dedup();
    words
}

/// The clause of a rule after what it waits for ("As ~ enters, ", "to cast this spell, "), the whole text when it opens with none.
fn clause(text: &str) -> Option<std::ops::Range<usize>> {
    let end = text.trim_end().len();
    let start = [" enters, ", " enter, ", "cast this spell, "]
        .iter()
        .filter_map(|lead| Some(text.find(lead)? + lead.len()))
        .min()
        .unwrap_or(0);
    (start < end).then_some(start..end)
}
