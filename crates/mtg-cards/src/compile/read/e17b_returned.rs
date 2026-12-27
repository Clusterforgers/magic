//! A return to the battlefield whose card enters with counters when it is of a kind: "Return target creature card from your
//! graveyard to the battlefield. If a Hero enters this way, it enters with two additional +1/+1 counters on it." The data
//! is one move that names the kind with the counters; the ability is written with the plain move and the sentence about the
//! counters after it.

use crate::compile::read::ability_json::{ability_of, value_of};
use serde_json::{Value, json};

use super::amounts::count_word;
use crate::ability::Ability;

/// The ability with the plain move in place of that one, and the sentences about the counters; `None` when the last
/// effect of the ability (or of its last mode) is not that move.
pub fn plain(ability: &Ability) -> Option<(Ability, Vec<String>)> {
    let mut value = value_of(ability)?;
    let effects = value
        .as_object_mut()?
        .values_mut()
        .next()?
        .get_mut("effects")?;
    let last = last_list(effects)?;
    let step = last.last_mut()?;
    let (plain, sentences) = split(step)?;
    *step = plain;
    Some((ability_of(&value).ok()?, sentences))
}

/// The effect list that ends the ability: the effects themselves, or those of the last mode when the one effect is modal.
fn last_list(effects: &mut Value) -> Option<&mut Vec<Value>> {
    let is_modal = effects
        .as_array()
        .is_some_and(|list| list.len() == 1 && list[0].get("Modal").is_some());
    if is_modal {
        return effects[0]["Modal"]["modes"]
            .as_array_mut()?
            .last_mut()?
            .get_mut("effects")?
            .as_array_mut();
    }
    effects.as_array_mut()
}

/// The plain move and the sentences of a move of one target whose card enters with counters when it is of a kind.
fn split(step: &Value) -> Option<(Value, Vec<String>)> {
    let target = &step.get("Move")?["what"];
    target.get("Target")?;
    let [entry] = step["Move"]["to"]["R6502BattlefieldAs"]["r122_typed_counters"]
        .as_array()?
        .as_slice()
    else {
        return None;
    };
    let entered = json!({"R6502BattlefieldAs": {"becomes": [], "r122_typed_counters": [entry]}});
    (*step == json!({"Move": {"to": entered, "what": target}})).then_some(())?;
    let [selector, counter, number] = entry.as_array()?.as_slice() else {
        return None;
    };
    let kind = kind_text(selector.as_array()?)?;
    let counters = counters_text(counter, number)?;
    let article = super::triggers::article(&kind);
    Some((
        json!({"Move": {"to": {"Battlefield": {}}, "what": target}}),
        vec![
            format!("If {article} {kind} enters this way, it enters with {counters} on it."),
            format!("It enters with {counters} on it if it's {article} {kind}."),
        ],
    ))
}

/// "Hero", "creature": the one kind the choice tests.
fn kind_text(selector: &[Value]) -> Option<String> {
    let [pred] = selector else {
        return None;
    };
    if let Some(kind) = pred.get("Type").and_then(Value::as_str) {
        return Some(kind.to_lowercase());
    }
    pred.get("Subtype")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// "an additional +1/+1 counter", "two additional +1/+1 counters".
fn counters_text(kind: &Value, number: &Value) -> Option<String> {
    (*kind == json!("+1/+1")).then_some(())?;
    let number = u32::try_from(number.as_u64()?).ok()?;
    Some(if number == 1 {
        "an additional +1/+1 counter".to_owned()
    } else {
        format!("{} additional +1/+1 counters", count_word(number)?)
    })
}
