//! "As ~ is turned face up, put five +1/+1 counters on it.", and "As ~ enters, put ..." for the other half of "As ~ enters
//! or is turned face up, put X +1/+1 counters on it, where X is ..." (checker only): the counters are written as those the
//! permanent enters with.

use serde_json::{Value, json};

use super::w4d_parts::wordings;
use crate::ability::Ability;

/// Adds the wordings of counters a permanent gets as it enters or is turned face up.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if !matches!(ability, Ability::Replacement { .. }) {
        return;
    }
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    for text in worded(&value, texts).unwrap_or_default() {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// The wordings, `None` when the replacement gives no counters or is about another event; `texts` are those the ability
/// has already.
fn worded(value: &Value, texts: &[String]) -> Option<Vec<String>> {
    value.pointer("/Replacement/by/WithCounters")?;
    let when = value.pointer("/Replacement/when")?;
    let enters = json!({"Enters": {"what": ["This"]}});
    if *when == enters {
        return Some(put_on(texts, "enters"));
    }
    if *when != json!({"TurnedFaceUp": {"what": ["This"]}}) {
        return None;
    }
    let mut plain = value.clone();
    *plain.pointer_mut("/Replacement/when")? = enters;
    Some(put_on(&wordings(&plain), "is turned face up"))
}

/// "~ enters with four +1/+1 counters on it" as "As ~ `event`, put four +1/+1 counters on it".
fn put_on(texts: &[String], event: &str) -> Vec<String> {
    texts
        .iter()
        .filter_map(|text| text.strip_prefix("~ enters with "))
        .map(|counters| format!("As ~ {event}, put {counters}"))
        .collect()
}
