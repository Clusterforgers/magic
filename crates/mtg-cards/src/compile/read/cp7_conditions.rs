//! cp7 conditions of conditional steps, in words and in the shapes the writers word. A condition is said the same
//! wherever it stands, so its words come from every place that says it: in context (`cp2_context`, `cp5_conditions`),
//! after "if" of a step, and how the spell itself was cast said of "this spell" ("If {R}{G} was spent to cast this
//! spell", "if mana from a Treasure was spent to cast this spell", "If this spell was cast from exile", "from anywhere
//! other than your hand", "If this spell's additional cost was paid", "If evidence was collected", "If the gift wasn't
//! promised"). A number a condition picks is said as the step with the number it has otherwise, then the step with the
//! other number under the condition (`cp7_picked`: "Counter target spell if its mana value is 2 or less. If this spell
//! was kicked, counter that spell if its mana value is 4 or less instead.").

use crate::compile::read::ability_json::{ability_of, value_of};
use std::fmt::Write as _;

use serde_json::{Value, json};

use mtg_core::mana::ManaType;

use crate::ability::Ability;
use crate::value::Condition;

/// The words of a condition after "if", in context or in any place that says it; none when nothing words it.
pub(super) fn cp7_words(
    condition: &Value,
    before: &[Value],
    targets: &Value,
    ability: &Ability,
) -> Vec<String> {
    // The words in context lead: they say the condition of this step, the others of any.
    let mut out = super::cp2_context::cp2_context_texts(condition, before, targets);
    let normal = cp7_normal(condition);
    if normal != *condition {
        out.extend(super::cp2_context::cp2_context_texts(
            &normal, before, targets,
        ));
    }
    if let Ok(typed) = serde_json::from_value::<Condition>(normal) {
        out.extend(super::conditional::condition_texts(&typed));
        out.extend(cp7_cast_texts(&typed, ability));
    }
    out.extend(cp7_said_otherwise(&cp7_normal(condition)));
    // "you won" says a clash's result: only a trigger on a clash has one.
    super::l293_events::l293_wordings(ability, &mut out);
    let mut seen = Vec::new();
    out.retain(|text| {
        let new = !text.is_empty() && !seen.contains(text) && cp7_fits(text, ability);
        seen.push(text.clone());
        new
    });
    out
}

/// The condition in the shapes the writers word: a count of the spell's one quality as the quality (`CastWith` of
/// `This` counted to one as the way it was cast), a stat of one object compared with a number as the object's quality
/// ("its mana value is 2 or less"), the gift's count as the paid additional cost, and the count of kicks against one or
/// none as kicked or not.
pub(super) fn cp7_normal(condition: &Value) -> Value {
    if let Some(count) = condition.get("CountOf")
        && count.get("subject") == Some(&json!("This"))
        && let Some([quality]) = count
            .get("selector")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
        && let Some(way) = quality.get("CastWith")
    {
        let held = json!({ "CastWith": way });
        return match cp7_one_or_none(count) {
            Some(true) => held,
            Some(false) => json!({ "Not": held }),
            None => condition.clone(),
        };
    }
    if let Some(compare) = condition.get("Compare")
        && let Some(stat) = compare.get("left").and_then(|left| left.get("Stat"))
        && let (Some(of), Some(kind), Some(op), Some(right)) = (
            stat.get("of"),
            stat.get("stat"),
            compare.get("op"),
            compare.get("right").filter(|right| right.is_i64()),
        )
    {
        return json!({ "Matches": { "subject": of, "selector": [{ "Compare": { "stat": kind, "op": op, "to": right } }] } });
    }
    if let Some(compare) = condition.get("Compare") {
        let paid = match compare.get("left") {
            Some(left) if left == &json!("Promised") => json!("AdditionalCostPaid"),
            Some(left) if left == &json!("Kicks") => json!("Kicked"),
            _ => return condition.clone(),
        };
        return match cp7_one_or_none(compare) {
            Some(true) => paid,
            Some(false) => json!({ "Not": paid }),
            None => condition.clone(),
        };
    }
    condition.clone()
}

/// Whether a comparison asks for one or more (`true`) or none (`false`) of a count that is one at most.
fn cp7_one_or_none(compare: &Value) -> Option<bool> {
    match (
        compare.get("op").and_then(Value::as_str)?,
        compare.get("right").and_then(Value::as_i64)?,
    ) {
        ("Ge" | "Eq", 1) | ("Gt", 0) => Some(true),
        ("Eq" | "Le", 0) | ("Lt", 1) => Some(false),
        _ => None,
    }
}

/// How the spell itself was cast, said of "this spell" (a spell) or of "it" too (a permanent's ability): the mana spent
/// to cast it ("{R}{G} was spent", "mana from a Treasure was spent", "{S} was spent"), the zone it was cast from, its
/// optional additional cost ("this spell's additional cost was paid", "evidence was collected", "the gift wasn't
/// promised") and kicked or not.
fn cp7_cast_texts(condition: &Condition, ability: &Ability) -> Vec<String> {
    let spell = matches!(ability, Ability::Spell { .. });
    let mut out = Vec::new();
    // An activation keeps the mana it spent as a spell does (CR 602.2b); other abilities read the spell the card was.
    let objects: &[&str] = match ability {
        Ability::Spell { .. } => &["cast this spell"],
        Ability::Activated { .. } | Ability::Loyalty { .. } => &["activate this ability"],
        _ => &["cast this spell", "cast it"],
    };
    if let Some(spent) = cp7_spent(condition) {
        for object in objects {
            out.push(format!("{spent} was spent to {object}"));
        }
    }
    match condition {
        Condition::AdditionalCostPaid if spell => {
            out.push("this spell's additional cost was paid".to_owned());
            out.push("evidence was collected".to_owned());
        }
        Condition::Not(inner) => match inner.as_ref() {
            Condition::AdditionalCostPaid if spell => {
                out.push("the gift wasn't promised".to_owned());
                out.push("this spell's additional cost wasn't paid".to_owned());
            }
            Condition::Kicked if spell => out.push("this spell wasn't kicked".to_owned()),
            _ => {}
        },
        _ => {}
    }
    if spell {
        out.extend(cp7_cast_from(condition));
    }
    out
}

/// The mana a condition asks was spent to cast the spell: "{R}{G}" for one of each of the colors, "mana from a
/// Treasure" and "{S}" (mana from a snow source, CR 107.4h) for one or more from that kind of source.
fn cp7_spent(condition: &Condition) -> Option<String> {
    let value = serde_json::to_value(condition).ok()?;
    if let Some(all) = value.get("All").and_then(Value::as_array) {
        let mut symbols = String::new();
        for part in all {
            let mana: ManaType = serde_json::from_value(part.get("ManaSpent")?.clone()).ok()?;
            write!(symbols, "{{{}}}", mana.symbol()).ok()?;
        }
        return (all.len() > 1).then_some(symbols);
    }
    let compare = value.get("Compare")?;
    let spent = compare.get("left")?.get("ManaSpent")?;
    let least = matches!(
        (
            compare.get("op").and_then(Value::as_str),
            compare.get("right").and_then(Value::as_i64)
        ),
        (Some("Ge"), Some(1)) | (Some("Gt"), Some(0))
    );
    if !least || spent.get("of").is_some_and(|of| !of.is_null()) {
        return None;
    }
    let from = spent.get("from")?;
    if from == &json!({ "subtypes": ["Treasure"] }) {
        return Some("mana from a Treasure".to_owned());
    }
    (from == &json!({ "supertypes": ["Snow"] })).then(|| "{S}".to_owned())
}

/// "this spell was cast from exile", "from a graveyard", "from your hand", "wasn't cast from your hand" and "was cast
/// from anywhere other than your hand": the zone the spell itself was cast from, counted as one of the spell or not.
fn cp7_cast_from(condition: &Condition) -> Vec<String> {
    let Ok(value) = serde_json::to_value(condition) else {
        return Vec::new();
    };
    let (selector, held) = if let Some(count) = value.get("CountOf") {
        if count.get("subject") != Some(&json!("This")) {
            return Vec::new();
        }
        let Some(held) = cp7_one_or_none(count) else {
            return Vec::new();
        };
        (count.get("selector").cloned().unwrap_or(json!([])), held)
    } else if let Some(matches) = value.get("Matches") {
        if matches.get("subject") != Some(&json!("This")) {
            return Vec::new();
        }
        (matches.get("selector").cloned().unwrap_or(json!([])), true)
    } else {
        return Vec::new();
    };
    let was = if held { "was" } else { "wasn't" };
    let zone = |name: &str| match name {
        "Exile" => Some("exile"),
        "Graveyard" => Some("a graveyard"),
        _ => None,
    };
    let Some(preds) = selector.as_array() else {
        return Vec::new();
    };
    match preds.as_slice() {
        [single] => single
            .get("WasCast")
            .and_then(|cast| cast.get("from"))
            .and_then(Value::as_str)
            .and_then(zone)
            .map_or_else(Vec::new, |zone| {
                vec![format!("this spell {was} cast from {zone}")]
            }),
        [first, second]
            if first == &json!({ "WasCast": { "from": "Hand" } })
                && second == &json!({ "OwnedBy": "You" }) =>
        {
            vec![format!("this spell {was} cast from your hand")]
        }
        [first, second]
            if held
                && first == &json!({ "WasCast": {} })
                && second
                    == &json!({ "AnyOf": [
                        { "Not": { "WasCast": { "from": "Hand" } } },
                        { "Not": { "OwnedBy": "You" } },
                    ] }) =>
        {
            vec!["this spell was cast from anywhere other than your hand".to_owned()]
        }
        _ => Vec::new(),
    }
}

/// The condition that holds exactly when a count compared with a number does not: "N or more" and "N-1 or fewer",
/// none and one or more; and the inner condition of a "not".
pub(super) fn cp7_negation(condition: &Value) -> Option<Value> {
    cp7_negations(condition).into_iter().next()
}

/// Every shape of [`cp7_negation`]: counts are whole numbers, so the opposite of "N or more" is "N-1 or fewer", "fewer
/// than N" and, for one, none; one object counted is one or none.
pub(super) fn cp7_negations(condition: &Value) -> Vec<Value> {
    if let Some(inner) = condition.get("Not") {
        return vec![inner.clone()];
    }
    let Some(key) = ["Compare", "CountOf"]
        .into_iter()
        .find(|key| condition.get(key).is_some())
    else {
        return Vec::new();
    };
    let Some(compare) = condition.get(key) else {
        return Vec::new();
    };
    let (Some(op), Some(right)) = (
        compare.get("op").and_then(Value::as_str),
        compare.get("right").and_then(Value::as_i64),
    ) else {
        return Vec::new();
    };
    let single = key == "CountOf"
        && compare
            .get("subject")
            .is_some_and(|subject| subject == "This" || subject.get("Target").is_some());
    let counted = cp7_counted(key, compare);
    let shapes: Vec<(&str, i64)> = match op {
        "Ge" if right == 1 && counted => vec![("Le", 0), ("Lt", 1), ("Eq", 0)],
        "Ge" => vec![("Le", right - 1), ("Lt", right)],
        "Gt" if right == 0 && counted => vec![("Le", 0), ("Lt", 1), ("Eq", 0)],
        "Gt" => vec![("Le", right), ("Lt", right + 1)],
        "Le" => vec![("Ge", right + 1), ("Gt", right)],
        "Lt" => vec![("Ge", right), ("Gt", right - 1)],
        "Eq" if right == 0 && counted => vec![("Ge", 1), ("Gt", 0)],
        "Eq" if right == 1 && single => vec![("Eq", 0)],
        _ => Vec::new(),
    };
    shapes
        .into_iter()
        .map(|(op, right)| {
            let mut negated = compare.clone();
            negated["op"] = json!(op);
            negated["right"] = json!(right);
            json!({ key: negated })
        })
        .collect()
}

/// The condition a condition that does not hold is the opposite of: the inner condition of a "not", and a count of
/// none, or of a number or fewer, as one or more, or more than that number; `None` for a condition that holds.
pub(super) fn cp7_positive(condition: &Value) -> Option<Value> {
    let normal = cp7_normal(condition);
    if let Some(inner) = normal.get("Not") {
        return Some(inner.clone());
    }
    let key = ["Compare", "CountOf"]
        .into_iter()
        .find(|key| normal.get(key).is_some())?;
    let compare = normal.get(key)?;
    match (
        compare.get("op")?.as_str()?,
        compare.get("right")?.as_i64()?,
    ) {
        ("Eq", 0) if cp7_counted(key, compare) => cp7_negation(&normal),
        ("Le" | "Lt", _) => cp7_negation(&normal),
        _ => None,
    }
}

/// The ability with a number a condition picks said as two steps: the step with the number it has otherwise, then
/// under the condition the step with the other number, which replaces it; none without such a number.
pub(super) fn cp7_picked(ability: &Ability) -> Vec<Ability> {
    let Some(original) = value_of(ability) else {
        return Vec::new();
    };
    let Some(head) = original
        .as_object()
        .and_then(|map| map.keys().next().cloned())
    else {
        return Vec::new();
    };
    let Some(effects) = original[&head].get("effects").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (at, effect) in effects.iter().enumerate() {
        let Some((condition, then, otherwise)) = cp7_when(effect) else {
            continue;
        };
        let (Some(step_held), Some(step_unheld)) =
            (cp7_with(effect, &then), cp7_with(effect, &otherwise))
        else {
            continue;
        };
        let otherwise =
            json!({ "If": { "condition": { "Not": condition }, "then": [step_unheld] } });
        let then = json!({ "If": { "condition": condition, "then": [step_held] } });
        // The writers say the first of two opposite steps as the one the other replaces: both go first once.
        for pair in [[otherwise.clone(), then.clone()], [then, otherwise]] {
            let mut value = original.clone();
            let Some(list) = value[&head]["effects"].as_array_mut() else {
                continue;
            };
            list.splice(at..=at, pair);
            if let Ok(form) = ability_of(&value) {
                out.push(form);
            }
        }
    }
    out
}

/// The first number a condition picks in the step (`When` of a condition, the number when it holds and when not).
fn cp7_when(value: &Value) -> Option<(Value, Value, Value)> {
    match value {
        Value::Object(map) => {
            if let Some(when) = map.get("When")
                && map.len() == 1
                && let (Some(condition), Some(then), Some(otherwise)) = (
                    when.get("condition"),
                    when.get("then"),
                    when.get("otherwise"),
                )
                && then.is_number()
                && otherwise.is_number()
            {
                return Some((condition.clone(), then.clone(), otherwise.clone()));
            }
            map.values().find_map(cp7_when)
        }
        Value::Array(items) => items.iter().find_map(cp7_when),
        _ => None,
    }
}

/// The step with its first number a condition picks replaced by `number`.
fn cp7_with(value: &Value, number: &Value) -> Option<Value> {
    let mut out = value.clone();
    cp7_replace_when(&mut out, number).then_some(out)
}

/// Replaces the first number a condition picks in the value by `number`; whether it found one.
fn cp7_replace_when(value: &mut Value, number: &Value) -> bool {
    match value {
        Value::Object(map) => {
            if map.len() == 1
                && map
                    .get("When")
                    .is_some_and(|when| when.get("then").is_some_and(Value::is_number))
            {
                *value = number.clone();
                return true;
            }
            map.values_mut()
                .any(|inner| cp7_replace_when(inner, number))
        }
        Value::Array(items) => items
            .iter_mut()
            .any(|inner| cp7_replace_when(inner, number)),
        _ => false,
    }
}

/// Whether the comparison counts, so its number is never below zero and none is "fewer than one": counts of objects,
/// counters, players, events and spent mana; a life total or a power may be.
fn cp7_counted(key: &str, compare: &Value) -> bool {
    if key == "CountOf" {
        return true;
    }
    match compare.get("left") {
        Some(Value::String(name)) => [
            "Kicks",
            "Promised",
            "ResolvedThisTurn",
            "ActivatedThisTurn",
            "ColorsSpent",
        ]
        .contains(&name.as_str()),
        Some(Value::Object(map)) => map.keys().next().is_some_and(|kind| {
            [
                "Count",
                "CountOf",
                "Counters",
                "Tallied",
                "Players",
                "ManaSpent",
            ]
            .contains(&kind.as_str())
        }),
        _ => false,
    }
}

/// Whether words fit the kind of ability they are said in: mana spent "to cast" a spell is not an activation's, nor the
/// other way round (CR 602.2b).
fn cp7_fits(words: &str, ability: &Ability) -> bool {
    match ability {
        Ability::Activated { .. } | Ability::Loyalty { .. } => !words.contains("spent to cast"),
        // A spell is "this spell", never "he" or "she" as a permanent's ability says its card.
        Ability::Spell { .. } => {
            !words.contains("to activate this ability")
                && !words.starts_with("he ")
                && !words.starts_with("she ")
        }
        _ => !words.contains("to activate this ability"),
    }
}

/// Words the print has for a condition beside the writers': "a permanent left the battlefield under your control this
/// turn" (revolt) and "your library has no cards in it".
fn cp7_said_otherwise(condition: &Value) -> Vec<String> {
    let Some(compare) = condition.get("Compare") else {
        return Vec::new();
    };
    let (Some(left), Some(op), Some(right)) = (
        compare.get("left"),
        compare.get("op").and_then(Value::as_str),
        compare.get("right").and_then(Value::as_i64),
    ) else {
        return Vec::new();
    };
    let revolt = json!({ "Tallied": { "who": "You", "what": "PermanentsLeftUnder" } });
    if left == &revolt && matches!((op, right), ("Ge", 1) | ("Gt", 0)) {
        return vec![
            "a permanent left the battlefield under your control this turn".to_owned(),
            "a permanent you controlled left the battlefield this turn".to_owned(),
        ];
    }
    let library = [
        json!({ "Count": [{ "OwnedBy": "You" }, { "In": "Library" }] }),
        json!({ "Count": [{ "In": "Library" }, { "OwnedBy": "You" }] }),
    ];
    if library.contains(left) && matches!((op, right), ("Eq" | "Le", 0) | ("Lt", 1)) {
        return vec![
            "your library has no cards in it".to_owned(),
            "there are no cards in your library".to_owned(),
        ];
    }
    Vec::new()
}

/// The ability with each run of steps under one condition said as one conditional step ("If C, discard a card, then
/// draw a card."); none when no two steps in a row share a condition.
pub(super) fn cp7_joined(ability: &Ability) -> Option<Ability> {
    let mut value = value_of(ability)?;
    let head = value.as_object()?.keys().next()?.clone();
    let effects = value[&head].get("effects")?.as_array()?.clone();
    let mut joined: Vec<Value> = Vec::new();
    let mut merged = false;
    for effect in effects {
        let alone = |effect: &Value| {
            effect
                .get("If")
                .filter(|body| body.get("otherwise").is_none())
                .and_then(|body| {
                    Some((
                        body.get("condition")?.clone(),
                        body.get("then")?.as_array()?.clone(),
                    ))
                })
        };
        if let (Some(last), Some((condition, then))) = (joined.last_mut(), alone(&effect))
            && let Some((before, _)) = alone(last)
            && before == condition
            && let Some(steps) = last["If"]["then"].as_array_mut()
        {
            steps.extend(then);
            merged = true;
            continue;
        }
        joined.push(effect);
    }
    if !merged {
        return None;
    }
    value[&head]["effects"] = Value::Array(joined);
    ability_of(&value).ok()
}
