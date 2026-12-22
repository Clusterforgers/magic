//! cp10: a continuous effect of several changes the print says one change after the other, each in its own words
//! and its own duration, joined by "and": "It gets +2/+2 until end of turn and can block an additional creature this
//! turn.", "Until end of turn, target creature you control has base power and toughness X/X and becomes a Giant in
//! addition to its other types." The writers word the effect as two effects of the same objects one after the other,
//! in either order, and the second sentence joins the first without its subject where each says its own change. An
//! effect that changes card types or colors is never split: the print says those in one phrase of their own.

use serde_json::{Value, json};

use crate::ability::Ability;
use crate::effect::Effect;

/// The most changes of one effect split apart.
const CP10_APART_MODS: usize = 4;

/// The most wordings of one split form joined.
const CP10_APART_TEXTS: usize = 128;

/// The subjects the writers open the second sentence with for the objects of the first.
const SUBJECTS: [&str; 6] = [
    "It ",
    "That creature ",
    "That permanent ",
    "They ",
    "Those creatures ",
    "Those permanents ",
];

/// Adds the wordings of an ability with a continuous effect of several changes, each change said apart and joined.
pub(super) fn cp10_apart_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    // Only an ability asked from outside the writers: a writer that splits a group out would join each part's words.
    if !texts.is_empty() || !super::written_memo::outer() {
        return;
    }
    let mut found = Vec::new();
    for (at, effect) in ability.effects().iter().enumerate() {
        let Effect::Continuous { .. } = effect else {
            continue;
        };
        let Ok(Value::Object(step)) = serde_json::to_value(effect) else {
            continue;
        };
        let Some(body) = step.get("Continuous") else {
            continue;
        };
        let Some(mods) = body.get("mods").and_then(Value::as_array) else {
            continue;
        };
        if mods.len() < 2 || mods.len() > CP10_APART_MODS || mods.iter().any(retypes) {
            continue;
        }
        for split in 1..mods.len() {
            let parts = [part(body, &mods[..split]), part(body, &mods[split..])];
            // The print says the changes in either order.
            for [first, second] in [parts.clone(), [parts[1].clone(), parts[0].clone()]] {
                let said = [predicates(&first, written), predicates(&second, written)];
                if said.iter().any(Vec::is_empty) {
                    continue;
                }
                let Some(twin) = split_at(ability, at, [first, second]) else {
                    continue;
                };
                for text in written(&twin).into_iter().take(CP10_APART_TEXTS) {
                    for joined in joined(&text, &said) {
                        if !found.contains(&joined) {
                            found.push(joined);
                        }
                    }
                }
            }
        }
    }
    texts.extend(found);
}

/// Whether the change sets card types or colors: the print says such a change with the rest in one phrase of its own
/// ("becomes a 4/4 Phyrexian Horror creature with flying"), never as changes joined by "and".
fn retypes(change: &Value) -> bool {
    let kind = change
        .as_object()
        .and_then(|map| map.keys().next())
        .map(String::as_str);
    matches!(
        kind,
        Some("SetTypes" | "AddType" | "SetCreatureTypes" | "SetColors")
    )
}

/// The effect with only these changes.
fn part(body: &Value, mods: &[Value]) -> Value {
    let mut part = body.clone();
    part["mods"] = Value::Array(mods.to_vec());
    part
}

/// The ability with its step `at` replaced by the two effects.
fn split_at(ability: &Ability, at: usize, parts: [Value; 2]) -> Option<Ability> {
    let mut value = serde_json::to_value(ability).ok()?;
    let head = value.as_object()?.keys().next()?.clone();
    let list = value.get_mut(&head)?.get_mut("effects")?.as_array_mut()?;
    let [first, second] = parts;
    list.splice(
        at..=at,
        [
            json!({ "Continuous": first }),
            json!({ "Continuous": second }),
        ],
    );
    serde_json::from_value(value).ok()
}

/// What the effect says of its objects without them: the wordings of the effect on the card itself without "~" and
/// a duration said before it.
fn predicates(body: &Value, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let mut alone = body.clone();
    alone["affected"] = json!("This");
    let Ok(probe) = serde_json::from_value::<Ability>(
        json!({ "Spell": { "effects": [{ "Continuous": alone }] } }),
    ) else {
        return Vec::new();
    };
    written(&probe)
        .into_iter()
        .filter_map(|text| {
            let said = text
                .strip_prefix("~ ")
                .or_else(|| text.split_once(", ~ ").map(|(_, said)| said))?;
            Some(said.strip_suffix('.').unwrap_or(said).to_owned())
        })
        .collect()
}

/// The wording with the sentence of the second effect joined to the one before it: ". It can block ..." as " and can
/// block ...", where the first effect's own words end the sentence before and the second's follow the subject.
fn joined(text: &str, said: &[Vec<String>; 2]) -> Vec<String> {
    let mut out = Vec::new();
    for subject in SUBJECTS {
        let mark = format!(". {subject}");
        let mut from = 0;
        while let Some(found) = text[from..].find(&mark) {
            let at = from + found;
            let rest = &text[at + mark.len()..];
            let before = &text[..at];
            if said[0].iter().any(|first| before.ends_with(first.as_str()))
                && said[1]
                    .iter()
                    .any(|second| rest.starts_with(second.as_str()))
            {
                out.push(format!("{} and {rest}", &text[..at]));
            }
            from = at + 1;
        }
    }
    out
}
