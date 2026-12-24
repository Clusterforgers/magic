//! clread9: a creature that can't be blocked while something holds, worded as it is printed (checker only): "as long as
//! it's attacking alone", "as long as its power is 3 or less", "as long as it's enchanted", "as long as you've sacrificed
//! an artifact this turn", "unless defending player controls three or more creatures that share a creature type". The
//! plain "can't be blocked" is written by its own writer; a filter that says no more than that the creature attacks says
//! nothing, as nothing else is blocked.

use serde_json::{Value, json};

use super::w4d_parts::wordings;
use crate::compile::read::amounts::count_word;

/// The wordings of a static that keeps creatures from being blocked under one condition.
pub(super) fn worded(value: &Value) -> Vec<String> {
    let Some(rule) = value.get("Static").and_then(Value::as_object) else {
        return Vec::new();
    };
    let known = ["affected", "mods", "condition"];
    if rule.keys().any(|key| !known.contains(&key.as_str()))
        || rule.get("mods") != Some(&json!(["CantBeBlocked"]))
    {
        return Vec::new();
    }
    let Some((plain, state)) = rule.get("affected").and_then(split) else {
        return Vec::new();
    };
    let when = match (rule.get("condition"), state) {
        (None, Some(state)) => state,
        (Some(condition), None) => match while_true(condition, &plain) {
            Some(when) => when,
            None => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let still = json!({"Static": {"affected": plain, "mods": ["CantBeBlocked"]}});
    wordings(&still)
        .iter()
        .filter_map(|text| text.strip_suffix('.'))
        .filter(|text| text.ends_with(" can't be blocked"))
        .flat_map(|text| when.iter().map(move |when| format!("{text} {when}.")))
        .collect()
}

/// The creatures without the filters that say when, and the words of the one state among them.
fn split(affected: &Value) -> Option<(Value, Option<Vec<String>>)> {
    let Some(all) = affected.get("Each").and_then(Value::as_array) else {
        return Some((affected.clone(), None));
    };
    let one = all.contains(&json!("This")) || all.contains(&json!({"Is": "Attached"}));
    let mut state = None;
    let mut left = Vec::new();
    for pred in all {
        if *pred == json!("Attacking") {
            continue;
        }
        match state_of(pred).filter(|_| one) {
            Some(_) if state.is_some() => return None,
            Some(said) => state = Some(said),
            None => left.push(pred.clone()),
        }
    }
    let creature = json!({"Type": "Creature"});
    let this =
        left.contains(&json!("This")) && left.iter().all(|p| *p == json!("This") || *p == creature);
    let attached = json!({"Is": "Attached"});
    let host = left.contains(&attached) && left.iter().all(|p| *p == attached || *p == creature);
    let plain = if this {
        json!("This")
    } else if host {
        json!("Attached")
    } else {
        json!({"Each": left})
    };
    Some((plain, state))
}

/// "its power is 3 or less", "it's enchanted": a filter on the one creature itself.
fn state_of(pred: &Value) -> Option<Vec<String>> {
    if *pred == json!({"HasAttached": [{"Subtype": "Aura"}]}) {
        return Some(both(&["it's enchanted".to_owned()]));
    }
    let compare = pred.get("Compare")?;
    let most = compare.get("to")?.as_u64()?;
    if compare.get("stat")? != "Power" || compare.get("op")? != "Le" {
        return None;
    }
    Some(both(
        &["its", "his", "her", "their"].map(|whose| format!("{whose} power is {most} or less")),
    ))
}

/// The facts after "as long as" and after "if".
fn both(facts: &[String]) -> Vec<String> {
    facts
        .iter()
        .flat_map(|fact| [format!("as long as {fact}"), format!("if {fact}")])
        .collect()
}

/// The words of a condition on such a static, with "as long as", "if" or "unless".
fn while_true(condition: &Value, plain: &Value) -> Option<Vec<String>> {
    let compare = condition.get("Compare")?;
    let left = compare.get("left")?;
    let op = compare.get("op")?.as_str()?;
    let right = compare.get("right")?.as_u64()?;
    if let Some(counted) = left.get("Count").and_then(Value::as_array) {
        return alone(counted, op, right, plain)
            .then(|| both(&["it's attacking alone".to_owned()]))
            .or_else(|| {
                // The player this one attacks: of a group, each creature has a defending player of its own.
                defender_controls(counted, op, right).filter(|_| *plain == json!("This"))
            });
    }
    if let Some(tally) = left.get("Tally") {
        let kind = tally.pointer("/filter/0/Type")?.as_str()?;
        let wanted = json!({"event": "Sacrificed", "who": "You", "filter": [{"Type": kind}]});
        let kind = with_article(&kind.to_lowercase());
        return (*tally == wanted && op == "Ge" && right == 1)
            .then(|| both(&[format!("you've sacrificed {kind} this turn")]));
    }
    let common = left.get("MostCommon").filter(|_| *plain == json!("This"))?;
    let theirs = json!({"of": [{"Type": "Creature"}, {"ControlledBy": "Defending"}], "stat": "CreatureType"});
    if *common != theirs || op != "Lt" || right < 2 {
        return None;
    }
    let word = count_word(u32::try_from(right).ok()?)?;
    Some(vec![format!(
        "unless defending player controls {word} or more creatures that share a creature type"
    )])
}

/// Whether no other creature attacks: none besides this one, or one in all.
fn alone(counted: &[Value], op: &str, right: u64, plain: &Value) -> bool {
    let (attacking, other) = (json!("Attacking"), json!("Other"));
    let creature = json!({"Type": "Creature"});
    let counted: Vec<&Value> = counted.iter().filter(|p| **p != creature).collect();
    let others = counted.len() == 2 && counted.contains(&&attacking) && counted.contains(&&other);
    let one = *plain == json!("This") || *plain == json!("Attached");
    op == "Eq"
        && (others && right == 0 && *plain == json!("This")
            || one && counted == [&attacking] && right == 1)
}

/// "as long as defending player controls an artifact land".
fn defender_controls(counted: &[Value], op: &str, right: u64) -> Option<Vec<String>> {
    if op != "Ge" || right != 1 || !counted.contains(&json!({"ControlledBy": "Defending"})) {
        return None;
    }
    let types: Vec<&str> = counted
        .iter()
        .filter_map(|pred| pred.get("Type")?.as_str())
        .collect();
    if types.len() + 1 != counted.len() || !(1..=2).contains(&types.len()) {
        return None;
    }
    let mut types: Vec<String> = types.iter().map(|kind| kind.to_lowercase()).collect();
    types.sort_unstable();
    Some(both(&[format!(
        "defending player controls {}",
        with_article(&types.join(" "))
    )]))
}

/// "an artifact", "a creature".
fn with_article(noun: &str) -> String {
    let article = if noun.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {noun}")
}
