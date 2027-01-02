//! A last sentence of a spell that a writer words by itself after the steps the renderers write: "It deals damage equal
//! to its power to each other creature."

use super::super::super::selectors::{Form, phrase_text};
use super::super::variants;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Pred, Ref, Selector};
use crate::value::{Amount, StatKind};

/// Adds the wordings of a spell that ends in one of the sentences, after the wordings of its other steps.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Ability::Spell { effects, .. } = ability else {
        return;
    };
    let Some(tail) = effects
        .split_last()
        .filter(|(_, head)| !head.is_empty())
        .and_then(|(last, _)| sentence(last))
    else {
        return;
    };
    let mut shorter = ability.clone();
    if let Ability::Spell { effects, .. } = &mut shorter {
        effects.pop();
    }
    texts.extend(
        variants(&shorter)
            .iter()
            .filter(|text| text.ends_with('.'))
            .map(|text| format!("{text} {tail}")),
    );
}

/// The sentence of the last step.
fn sentence(last: &Effect) -> Option<String> {
    match last {
        Effect::DealDamage {
            source: Some(Ref::Target(0)),
            to: Ref::Each(group),
            amount:
                Amount::Stat {
                    of: Ref::Target(0),
                    stat: StatKind::Power,
                },
            ..
        } => {
            let others = Pred::Not(Box::new(Pred::Is(Ref::Target(0))));
            let rest = Selector(
                group
                    .0
                    .iter()
                    .filter(|pred| **pred != others)
                    .cloned()
                    .collect(),
            );
            (rest.0.len() + 1 == group.0.len()).then_some(())?;
            let kind = phrase_text(&rest, Form::Each)?;
            Some(format!(
                "It deals damage equal to its power to each other {kind}."
            ))
        }
        _ => None,
    }
}
