//! clw: the two statics of an Aura that does one thing to a creature of a kind and another to any other: "Enchanted
//! creature gets +3/+3 as long as it's a Zombie. Otherwise, it gets -3/-3."

use serde_json::{Value, json};

use crate::ability::Ability;

/// The words both statics begin with.
const CREATURE: &str = "Enchanted creature ";

/// The wordings of the two statics as one sentence and its "Otherwise".
pub(super) fn clw_pair_texts(first: &Ability, second: &Ability) -> Vec<String> {
    let statics = |ability: &Ability| {
        matches!(ability, Ability::Static { .. })
            .then(|| serde_json::to_value(ability).ok())
            .flatten()
            .and_then(|json| json.get("Static").cloned())
    };
    let (Some(when), Some(other)) = (statics(first), statics(second)) else {
        return Vec::new();
    };
    let opposite = attached_kind(when.get("condition"))
        .zip(kind_of_other(&other))
        .is_some_and(|(kind, not)| not == negated(&kind));
    if when.get("affected") != Some(&json!("Attached")) || !opposite {
        return Vec::new();
    }
    // The second static of the attached creature whatever it is, for its verbs.
    let mut always = other;
    if let Some(fields) = always.as_object_mut() {
        fields.insert("affected".to_owned(), json!("Attached"));
        fields.remove("condition");
    }
    let Ok(always) = serde_json::from_value::<Ability>(json!({ "Static": always })) else {
        return Vec::new();
    };
    let others = super::written_variants(&always);
    super::written_variants(first)
        .iter()
        .filter(|text| {
            text.starts_with(CREATURE) && text.contains(" as long as it's ") && !text.contains(". ")
        })
        .flat_map(|text| {
            others
                .iter()
                .filter_map(|other| other.strip_prefix(CREATURE))
                .filter(|other| !other.contains("creature") && !other.contains(". "))
                .map(move |other| format!("{}. Otherwise, it {other}", text.trim_end_matches('.')))
        })
        .collect()
}

/// The predicates without the type an enchanted creature has anyway.
fn without_creature(selector: &Value) -> Option<Vec<Value>> {
    let creature = json!({"Type": "Creature"});
    let kept = selector
        .as_array()?
        .iter()
        .filter(|pred| **pred != creature);
    Some(kept.cloned().collect())
}

/// The kind a condition asks of the attached creature.
fn attached_kind(condition: Option<&Value>) -> Option<Vec<Value>> {
    let matches = condition?.get("Matches")?;
    (matches.get("subject")? == "Attached")
        .then(|| without_creature(matches.get("selector")?))
        .flatten()
        .filter(|kind| !kind.is_empty())
}

/// The kind the second static asks, in its group or in its condition.
fn kind_of_other(other: &Value) -> Option<Vec<Value>> {
    let affected = other.get("affected")?;
    if affected == "Attached" {
        return attached_kind(other.get("condition"));
    }
    let attached = json!({"Is": "Attached"});
    let group = without_creature(affected.get("Each")?)?;
    let alone = other.get("condition").is_none_or(Value::is_null) && group.contains(&attached);
    alone.then(|| group.into_iter().filter(|pred| *pred != attached).collect())
}

/// The predicates that hold for exactly the objects the kind does not.
fn negated(kind: &[Value]) -> Vec<Value> {
    let nots: Vec<Value> = kind.iter().map(|pred| json!({ "Not": pred })).collect();
    match nots.as_slice() {
        [_] => nots,
        _ => vec![json!({ "AnyOf": nots })],
    }
}
