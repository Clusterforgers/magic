//! czd: a step the rules hold after an "if" or a "may" has a sentence of its own. "You may gain 2 life and draw a card"
//! holds the draw under the "may", so an ability that draws in any case never says it; and "You may gain 2 life. Draw a
//! card." draws in any case, so an ability that holds the draw under the "may" never says that.

use serde_json::Value;

use super::clx_steps::{entry, list};
use crate::ability::Ability;
use crate::effect::Effect;

/// What a later step holds when its own words may ask or offer something.
const ASKS: [&str; 14] = [
    "\"If",
    "\"May",
    "\"Pay",
    "\"When",
    "\"Choose",
    "\"Copy",
    "\"Cast",
    "\"Search",
    "\"Reflexive",
    "\"DelayedTrigger",
    "\"Rule",
    "\"Instead",
    "\"StillResolves",
    "\"min\"",
];

/// What a later step holds when it names something of an earlier one.
const NAMES: [&str; 6] = [
    "\"Bound\"",
    "\"Target\"",
    "\"Triggering",
    "\"This\"",
    "Performed",
    // The shuffle that ends a search.
    "Shuffle",
];

/// Whether the last of the first `count` steps asks or offers and the step after it does not ask for itself: joined to
/// it, that step would stand under the "if" or the "may". An "otherwise" leaves no case open.
pub(super) fn open(steps: &[Value], count: usize) -> bool {
    let last = count.checked_sub(1).and_then(|at| steps.get(at));
    let opens = match last.and_then(entry) {
        Some(("If", body)) => list(body, "otherwise").is_empty(),
        Some(("May", _)) => true,
        _ => false,
    };
    opens && steps.get(count).is_none_or(|next| next.get("If").is_none())
}

/// Whether the steps joined to one sentence would spread an "if" or a "may" over a step the rules hold outside it.
pub(super) fn spreads(group: &[Effect]) -> bool {
    group.windows(2).any(|pair| {
        let opens = match &pair[0] {
            Effect::If { otherwise, .. } => otherwise.is_empty(),
            Effect::May { .. } => true,
            _ => false,
        };
        opens && !matches!(pair[1], Effect::If { .. })
    })
}

/// Drops the wordings whose last sentence asks or offers when the last steps of the rules do neither.
pub(super) fn keep_apart(ability: &Ability, texts: &mut Vec<String>) {
    let (Ability::Triggered { effects, .. }
    | Ability::Activated { effects, .. }
    | Ability::Loyalty { effects, .. }
    | Ability::Spell { effects, .. }) = ability
    else {
        return;
    };
    if texts.is_empty() || effects.is_empty() {
        return;
    }
    let Ok(Value::Array(steps)) = serde_json::to_value(effects) else {
        return;
    };
    let plain = |step: Option<&Value>| {
        let said = step.map_or_else(String::new, Value::to_string);
        !ASKS.iter().any(|word| said.contains(word))
    };
    if open(&steps, steps.len() - 1) && plain(steps.last()) {
        // "If you don't cast it, put it into your hand": the rules put it there in any case, where it still lies.
        let put = steps.last().is_some_and(|step| step.get("Move").is_some());
        let left = |text: &String| put && text.contains(". If you don't ");
        texts.retain(|text| !opens(text) || left(text));
    }
    // The last of the steps under it names nothing of theirs, so only an "if" or a "may" of its sentence ties it to them.
    let held = steps
        .last()
        .filter(|_| open(&steps, steps.len()))
        .and_then(entry)
        .map(|(kind, body)| list(body, if kind == "May" { "effects" } else { "then" }));
    if let Some([_, .., last]) = held
        && plain(Some(last))
        && !NAMES.iter().any(|name| last.to_string().contains(name))
    {
        // An "if" right after the event asks for the whole ability, and "When you do" for what follows it.
        let whole = |text: &String| {
            ["\"", ", if ", ". When "]
                .iter()
                .any(|tie| text.contains(tie))
        };
        texts.retain(|text| opens(text) || whole(text) || !text.contains(". "));
    }
}

/// Whether the last sentence that is no limit of the ability asks "if" or offers "may", in no quoted ability.
fn opens(text: &str) -> bool {
    if text.contains('"') {
        return false;
    }
    let text = text.replace('\n', " ");
    let sentence = text
        .trim_end_matches('.')
        .rsplit(". ")
        .find(|part| !part.starts_with("Activate ") && !part.starts_with("This ability "))
        .unwrap_or_default();
    // An intervening "if" and the event stand before the steps.
    let steps = match sentence.split_once(", if ") {
        Some((_, rest)) => rest.split_once(", ").map_or("", |(_, steps)| steps),
        None => sentence,
    };
    [" may ", " if "].iter().any(|word| steps.contains(word)) || steps.starts_with("If ")
}
