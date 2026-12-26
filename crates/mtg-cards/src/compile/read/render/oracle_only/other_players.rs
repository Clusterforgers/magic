//! A sacrifice by the opponents is worded with "of their choice": "Whenever a creature you control dies, each opponent
//! sacrifices a creature of their choice."

use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::Ref;
use crate::seek::Seek as _;

/// Adds the wordings with "of their choice" after a sacrifice.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if !ability.effects().iter().any(by_opponents) {
        return;
    }
    let chosen: Vec<String> = texts
        .iter()
        .filter_map(|text| of_their_choice(text))
        .collect();
    texts.extend(chosen);
}

/// Whether the effect is done by every opponent.
fn by_opponents(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::Sacrifice {
            who: Ref::Opponents,
            ..
        } | Effect::Discard {
            who: Ref::Opponents,
            ..
        } | Effect::Mill {
            who: Ref::Opponents,
            ..
        } | Effect::LoseLife {
            who: Ref::Opponents,
            ..
        } | Effect::GainLife {
            who: Ref::Opponents,
            ..
        } | Effect::Draw {
            who: Ref::Opponents,
            ..
        }
    )
}

/// The text with "of their choice" at the end of the sentence of a sacrifice of one object.
fn of_their_choice(text: &str) -> Option<String> {
    let at = text.place_of(" sacrifices a")?;
    let end = at + text[at..].find('.')?;
    let sentence = &text[at..end];
    (!sentence.contains(" of their choice"))
        .then(|| format!("{} of their choice{}", &text[..end], &text[end..]))
}
