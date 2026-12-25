//! More damage instead, which can't be prevented (checker only): "~ deals 4 damage to any target. If you attacked this
//! turn, instead ~ deals 5 damage to that permanent or player and the damage can't be prevented." The spell is written
//! with damage that can be prevented, whose last words make way for these.

use serde_json::{Value, json};

use super::w4d_parts::wordings;
use crate::ability::Ability;

/// Adds the wordings of a spell with one target whose one step deals one damage or the other.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if !matches!(ability, Ability::Spell { .. }) {
        return;
    }
    if let Ok(value) = serde_json::to_value(ability) {
        texts.extend(worded(&value).unwrap_or_default());
    }
}

/// The wordings of the spell without the mark, with the words of the mark.
fn worded(value: &Value) -> Option<Vec<String>> {
    let rules = value.get("Spell")?;
    (*rules.get("targets")? == json!([{ "what": "AnyTarget" }])).then_some(())?;
    let [step] = rules.get("effects")?.as_array()?.as_slice() else {
        return None;
    };
    let held = step.get("If")?;
    let more = one_damage(held.get("then")?, true)?;
    one_damage(held.get("otherwise")?, false)?;
    let mut plain = value.clone();
    plain["Spell"]["effects"][0]["If"]["then"] = json!([
        { "DealDamage": { "to": { "Target": 0 }, "amount": more } }
    ]);
    let endings = ["~", "it"].map(|who| (who, format!(", {who} deals {more} damage instead.")));
    let texts = wordings(&plain);
    let said = texts.iter().flat_map(|text| {
        endings.iter().filter_map(move |(who, ending)| {
            let before = text.strip_suffix(ending.as_str())?;
            Some(format!(
                "{before}, instead {who} deals {more} damage to that permanent or player and the damage can't be prevented."
            ))
        })
    });
    Some(said.collect())
}

/// The number of the one damage the steps deal to the target, with or without the mark.
fn one_damage(steps: &Value, unpreventable: bool) -> Option<u64> {
    let amount = steps.pointer("/0/DealDamage/amount")?.as_u64()?;
    let mut damage = json!({ "to": { "Target": 0 }, "amount": amount });
    if unpreventable {
        damage["unpreventable"] = json!(true);
    }
    (*steps == json!([{ "DealDamage": damage }])).then_some(amount)
}
