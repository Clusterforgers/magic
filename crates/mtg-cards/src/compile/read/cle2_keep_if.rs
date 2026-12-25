//! A condition is said where the rules check it (CR 603.4). "When E, if C, X." checks C as the event happens and again
//! on resolution: a step `If` alone checks it on resolution, so an ability with such a step says it that way only when
//! its event asks C too. "When E, X unless C." checks C on resolution alone: an ability whose own `if` is C never says
//! it. "It deals that much damage" after "Whenever a creature you control deals damage" is said of that creature, never of the
//! card with the ability. The writers word any of these on their way to another, so the wordings are judged once they are all written.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use crate::ability::Ability;

/// Drops the wordings that say a condition the ability checks at another time, or damage by another source.
pub(super) fn cle2_keep(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    keep_if(ability, written, texts);
    keep_dealer(ability, texts);
}

/// Drops "it deals" after the damage of another source than the card when the card's own ability deals the damage.
fn keep_dealer(ability: &Ability, texts: &mut Vec<String>) {
    let Ability::Triggered { when, effects, .. } = ability else {
        return;
    };
    if !texts.iter().any(|text| text.contains(", it deals ")) {
        return;
    }
    let (Ok(when), Ok(effects)) = (serde_json::to_value(when), serde_json::to_value(effects))
    else {
        return;
    };
    let event = when.get("Batch").unwrap_or(&when);
    // "~ is dealt damage" names no source: "it" is the card then.
    let another = event
        .pointer("/DealsDamage/source")
        .is_some_and(|source| *source != json!([]) && *source != json!(["This"]));
    let by_the_card = effects.as_array().into_iter().flatten().any(|step| {
        step.get("DealDamage")
            .is_some_and(|deals| deals.get("source").is_none_or(|by| *by == json!("This")))
    });
    if another && by_the_card {
        texts.retain(|text| !text.contains(", it deals "));
    }
}

/// Drops the wordings that say a condition the ability checks at another time.
fn keep_if(ability: &Ability, written: fn(&Ability) -> Vec<String>, texts: &mut Vec<String>) {
    let Ability::Triggered {
        when,
        intervening_if,
        effects,
        ..
    } = ability
    else {
        return;
    };
    if intervening_if.is_some() {
        if !texts.iter().any(|text| text.contains(" unless ")) {
            return;
        }
        let mut free = ability.clone();
        if let Ability::Triggered { intervening_if, .. } = &mut free {
            *intervening_if = None;
        }
        // The steps may say an "unless" of their own ("counter it unless that player pays {1}").
        if !written(&free).iter().any(|text| text.contains(" unless ")) {
            texts.retain(|text| !text.contains(" unless "));
        }
        return;
    }
    if !texts.iter().any(|text| after_event(text)) {
        return;
    }
    let first = effects
        .first()
        .and_then(|effect| serde_json::to_value(effect).ok());
    let Some(condition) = first
        .as_ref()
        .and_then(|step| step.get("If")?.get("condition"))
    else {
        return;
    };
    if !serde_json::to_value(when).is_ok_and(|when| asks(&when, condition)) {
        texts.retain(|text| !after_event(text));
    }
}

/// Whether the wording says a condition right after the event of its trigger: "When ~ enters, if C, X.".
fn after_event(text: &str) -> bool {
    let start = text.cut_once(" — ").map_or(text, |(_, rest)| rest);
    let sentence = start.cut_once(". ").map_or(start, |(first, _)| first);
    ["When ", "Whenever ", "At the "]
        .iter()
        .any(|opening| sentence.starts_with(opening))
        && sentence.contains(", if ")
}

/// Whether the event's own data holds every quality the condition asks of the object of the event or of the source.
fn asks(when: &Value, condition: &Value) -> bool {
    let counted = condition
        .pointer("/Compare/left/CountOf/filter")
        .or_else(|| condition.pointer("/Compare/left/Count"))
        .or_else(|| condition.pointer("/CountOf/selector"))
        .or_else(|| condition.pointer("/Matches/selector"));
    counted
        .and_then(Value::as_array)
        .is_some_and(|asked| !asked.is_empty() && asked.iter().all(|quality| holds(when, quality)))
}

/// Whether the JSON holds the quality anywhere.
fn holds(value: &Value, quality: &Value) -> bool {
    value == quality
        || *quality == json!("This")
        || match value {
            Value::Array(parts) => parts.iter().any(|part| holds(part, quality)),
            Value::Object(parts) => parts.values().any(|part| holds(part, quality)),
            _ => false,
        }
}
