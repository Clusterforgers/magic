//! A choice made as the ability resolves is told apart from the modes chosen as it goes on the stack (CR 608.2d, 700.2):
//! "put your choice of a +1/+1 counter or two charge counters on target artifact" has no modes, since only "Choose one —"
//! and its bullets make them. The choice is a `OneOf`, worded as the modes with the same steps are without those words.

use serde_json::{Value, json};

use crate::ability::Ability;
use crate::compile::read::distinct::Distinct as _;

/// Whether the text says that modes are chosen.
fn says_modes(text: &str) -> bool {
    text.contains('•') || text.contains("hoose")
}

/// The ability whose modes are the options of its one step, a `OneOf` of the controller; none for any other ability.
fn as_modes(ability: &Ability) -> Option<Ability> {
    let mut value = serde_json::to_value(ability).ok()?;
    let body = value
        .as_object_mut()?
        .values_mut()
        .next()?
        .as_object_mut()?;
    let [step] = body.get("effects")?.as_array()?.as_slice() else {
        return None;
    };
    let choice = step.as_object()?.get("OneOf")?.as_object()?;
    if choice.contains_key("who") {
        return None;
    }
    let options = choice.get("options")?.as_array()?.clone();
    let targets = body.remove("targets").unwrap_or_else(|| json!([]));
    let modes: Vec<Value> = options
        .into_iter()
        .map(|effects| json!({ "targets": targets, "effects": effects }))
        .collect();
    body.insert("effects".into(), json!([{ "Modal": { "modes": modes } }]));
    serde_json::from_value(value).ok()
}

/// Whether the ability has modes its controller chooses.
fn has_modes(ability: &Ability) -> bool {
    fn within(value: &Value) -> bool {
        match value {
            Value::Object(map) => map
                .iter()
                .any(|(key, inner)| key == "Modal" || within(inner)),
            Value::Array(all) => all.iter().any(within),
            _ => false,
        }
    }
    serde_json::to_value(ability).is_ok_and(|value| within(&value))
}

/// Adds the wordings of a choice among options that `write` gives its modes, the ones that say no mode is chosen.
pub(super) fn add(
    ability: &Ability,
    write: impl Fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if let Some(modes) = as_modes(ability) {
        let said = write(&modes).into_iter().filter(|text| !says_modes(text));
        texts.add_new(said);
    }
}

/// Keeps of the wordings of an ability with modes the ones that say they are chosen.
pub(super) fn keep(ability: &Ability, texts: &mut Vec<String>) {
    if texts.iter().any(|text| !says_modes(text)) && has_modes(ability) {
        texts.retain(|text| says_modes(text));
    }
}
