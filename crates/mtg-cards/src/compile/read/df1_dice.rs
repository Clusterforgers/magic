//! df1: a result of a die roll compared with a number, said after the roll ("roll a six-sided die. If the result is equal
//! to or less than the number of Robots you control, create ..."). The writers of results say the rows of a table alone.

use crate::compile::read::ability_json::value_of;
use serde_json::{Value, json};

use crate::ability::Ability;

/// How many wordings of the number and of the steps the rule says.
const DF1_DICE_TAKE: usize = 4;

/// The wordings of an ability that ends in one roll whose every result meets one condition on the result.
pub(super) fn df1_dice_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if !texts.iter().any(|text| text.ends_with(" die.")) {
        return;
    }
    let Some(value) = value_of(ability) else {
        return;
    };
    let Some((op, right, then)) = compared(&value) else {
        return;
    };
    let alone = |effects: Value| -> Vec<String> {
        serde_json::from_value::<Ability>(json!({ "Spell": { "effects": effects } })).map_or_else(
            |_| Vec::new(),
            |ability| written(&ability).into_iter().take(DF1_DICE_TAKE).collect(),
        )
    };
    let numbers: Vec<String> = alone(json!([{ "GainLife": { "amount": right } }]))
        .iter()
        .filter_map(|text| {
            text.strip_prefix("You gain life equal to ")?
                .strip_suffix('.')
        })
        .map(str::to_owned)
        .collect();
    let steps = alone(then.clone());
    let mut more = Vec::new();
    for text in texts.iter().filter(|text| text.ends_with(" die.")) {
        for number in &numbers {
            for step in &steps {
                let mut letters = step.chars();
                let first = letters.next().map(|first| first.to_ascii_lowercase());
                let step: String = first.into_iter().chain(letters).collect();
                more.push(format!("{text} If the result is {op} {number}, {step}"));
            }
        }
    }
    texts.extend(more);
}

/// The comparison's words, its number and its steps, when the ability's last effect is a roll whose one row takes every
/// result and holds one condition comparing the result, with nothing otherwise.
fn compared(value: &Value) -> Option<(&'static str, &Value, &Value)> {
    let (_, body) = value.as_object()?.iter().next()?;
    let roll = body
        .get("effects")?
        .as_array()?
        .last()?
        .get("RollDice")?
        .as_object()?;
    if roll.len() != 2 {
        return None;
    }
    let [row] = roll.get("results")?.as_array()?.as_slice() else {
        return None;
    };
    if row.get("from")?.as_u64()? != 1 || row.get("to")? != roll.get("sides")? {
        return None;
    }
    let [step] = row.get("effects")?.as_array()?.as_slice() else {
        return None;
    };
    let step = step.get("If")?;
    if step
        .get("otherwise")
        .is_some_and(|steps| steps.as_array().is_none_or(|steps| !steps.is_empty()))
    {
        return None;
    }
    let compare = step.get("condition")?.get("Compare")?;
    if *compare.get("left")? != json!({ "DieResult": "Only" }) {
        return None;
    }
    let op = match compare.get("op")?.as_str()? {
        "Le" => "equal to or less than",
        "Lt" => "less than",
        "Ge" => "equal to or greater than",
        "Gt" => "greater than",
        "Eq" => "equal to",
        _ => return None,
    };
    Some((op, compare.get("right")?, step.get("then")?))
}
