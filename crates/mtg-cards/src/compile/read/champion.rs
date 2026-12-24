//! Champion (CR 702.72): "Champion a Goblin" stands for a trigger that sacrifices the creature unless it exiles another
//! creature of the type for as long as it stays. The data is that one trigger; the renderers write its steps, this
//! writes the keyword line the card prints.

use crate::ability::Ability;
use crate::compile::read::ability_json::value_of;
use serde_json::{Value, json};

/// The trigger the keyword stands for, over the creatures `choices` names. A champion gone before the trigger resolves
/// exiles the card for good: the return is a separate ability that finds nothing (the Oracle ruling).
fn trigger(choices: &Value) -> Value {
    json!({"Triggered": {
        "when": {"ZoneChange": {"what": ["This"], "to": "Battlefield"}},
        "effects": [
            {"Choose": {"from": {"Each": choices}, "count": {"min": 0, "max": 1}, "as": "champion"}},
            {"If": {"condition": {"Compare": {
                "left": {"Count": [{"Is": "This"}, {"In": "Battlefield"}]}, "op": "Eq", "right": 0}},
                "then": [{"Exile": {"what": {"Bound": "champion"}}}]}},
            {"Exile": {"what": {"Bound": "champion"}, "duration": "WhileSourceOnBattlefield"}},
            {"If": {"condition": {"Not": "Performed"}, "then": [{"Sacrifice": {"filter": ["This"]}}]}}]}})
}

/// The type words of the trigger's choice ("creature", or the subtypes), `None` when the ability is not a champion.
fn words(value: &Value) -> Option<Vec<String>> {
    let first = value.get("Triggered")?.get("effects")?.get(0)?;
    let each = first.get("Choose")?.get("from")?.get("Each")?.as_array()?;
    let kind = each.first()?;
    let named = |pred: &Value| -> Option<String> {
        if pred.get("Type").and_then(Value::as_str) == Some("Creature") {
            return Some("creature".to_owned());
        }
        pred.get("Subtype")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let words: Vec<String> = match kind.get("AnyOf") {
        Some(any) => any.as_array()?.iter().map(named).collect::<Option<_>>()?,
        None => vec![named(kind)?],
    };
    let any_of = |words: &[String]| match words {
        [one] if one == "creature" => {
            json!([{"Type": "Creature"}, "Other", {"ControlledBy": "You"}])
        }
        [one] => json!([{"Subtype": one}, "Other", {"ControlledBy": "You"}]),
        many => json!([
            {"AnyOf": many.iter().map(|word| json!({"Subtype": word})).collect::<Vec<_>>()},
            "Other",
            {"ControlledBy": "You"}]),
    };
    (trigger(&any_of(&words)) == *value && !words.is_empty()).then_some(words)
}

/// "a Goblin", "an Elf", "a creature".
fn with_article(word: &str) -> String {
    let article = if word.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {word}")
}

/// The keyword line of a champion trigger ("Champion a Goblin or Shaman"); `None` for any other ability.
pub fn champion_line(ability: &Ability) -> Option<String> {
    let value = value_of(ability)?;
    let words = words(&value)?;
    let (first, rest) = words.split_first()?;
    let mut line = format!("Champion {}", with_article(first));
    for word in rest {
        line.push_str(" or ");
        line.push_str(word);
    }
    Some(line)
}
