//! "Those creatures": a rule over the objects a step before it named, which are bound as the resolution names them, told
//! apart from the same words said again as a group ("Tap all creatures target player controls. Creatures that player
//! controls don't untap ..."), which later arrivals join (CR 611.2c). The renderers word a group; the bound form is
//! written as the group and keeps the wordings that point back, and the group keeps the others.

use crate::compile::read::ability_json::{ability_of, value_of};
use serde_json::{Value, json};

use crate::ability::Ability;

/// The modifications that restrict an object without changing its characteristics.
const RESTRICTIONS: [&str; 6] = [
    "CantAttack",
    "CantAttackYou",
    "CantBlock",
    "DoesntUntap",
    "CantBeBlocked",
    "CantBeBlockedBy",
];

/// The predicates that name objects by what they are doing or what happened to them: a group with one is fixed.
const FIXED: [&str; 4] = ["Attacking", "Blocking", "DamagedBy", "Bound"];

/// The wordings of an ability that binds a group before it acts on it: those of the group that point back at it. None
/// for any other ability.
pub(super) fn fm4_bound_texts(
    ability: &Ability,
    write: impl Fn(&Ability) -> Vec<String>,
) -> Option<Vec<String>> {
    let mut value = value_of(ability)?;
    let effects = effects_mut(&mut value)?;
    let at = effects.iter().position(|effect| {
        effect.pointer("/Bind/what/Each").is_some() && effect.pointer("/Bind/adds").is_none()
    })?;
    let bind = effects.remove(at);
    let group = bind.pointer("/Bind/what")?.clone();
    let bound = json!({ "Bound": bind.pointer("/Bind/as")? });
    let used: usize = effects
        .iter_mut()
        .skip(at)
        .map(|effect| put(effect, &bound, &group))
        .sum();
    (used > 1 && restricted_again(effects, &group)).then_some(())?;
    let plain: Ability = ability_of(&value).ok()?;
    let mut texts = write(&plain);
    texts.retain(|text| points_back(text));
    Some(texts)
}

/// Takes the wordings that point back from an ability whose rule names the group again.
pub(super) fn fm4_keep_group(ability: &Ability, texts: &mut Vec<String>) {
    if !texts.iter().any(|text| points_back(text)) {
        return;
    }
    let Some(mut value) = value_of(ability) else {
        return;
    };
    let Some(effects) = effects_mut(&mut value) else {
        return;
    };
    let again = effects.windows(2).any(|pair| {
        group_of(&pair[0]).is_some_and(|group| {
            let text = group.to_string();
            group.get("Each").is_some()
                && !FIXED
                    .iter()
                    .any(|word| text.contains(&format!("\"{word}\"")))
                && restricts(&pair[1])
                && group_of(&pair[1]) == Some(group)
        })
    });
    if again {
        texts.retain(|text| !points_back(text));
    }
}

fn points_back(text: &str) -> bool {
    let text = text.to_lowercase();
    [
        "those ",
        "they can't ",
        "they don't ",
        "they attack ",
        "detain ",
    ]
    .iter()
    .any(|word| text.contains(word))
}

fn effects_mut(value: &mut Value) -> Option<&mut Vec<Value>> {
    value
        .as_object_mut()?
        .values_mut()
        .next()?
        .get_mut("effects")?
        .as_array_mut()
}

/// Writes `new` for every `old` in the value; how many it wrote.
fn put(value: &mut Value, old: &Value, new: &Value) -> usize {
    if value == old {
        *value = new.clone();
        return 1;
    }
    match value {
        Value::Object(fields) => fields.values_mut().map(|inner| put(inner, old, new)).sum(),
        Value::Array(items) => items.iter_mut().map(|inner| put(inner, old, new)).sum(),
        _ => 0,
    }
}

/// Whether a rule after another step is over the group.
fn restricted_again(effects: &[Value], group: &Value) -> bool {
    effects
        .iter()
        .skip(1)
        .any(|effect| restricts(effect) && group_of(effect) == Some(group))
}

/// Whether the effect is a rule over the objects it names and changes none of their characteristics.
fn restricts(effect: &Value) -> bool {
    if effect.get("Rule").is_some() {
        return true;
    }
    effect
        .pointer("/Continuous/mods")
        .and_then(Value::as_array)
        .is_some_and(|mods| {
            mods.iter().all(|wanted| {
                let name = wanted
                    .as_str()
                    .or_else(|| wanted.as_object()?.keys().next().map(String::as_str));
                name.is_some_and(|name| RESTRICTIONS.contains(&name))
            })
        })
}

/// What the effect acts on.
fn group_of(effect: &Value) -> Option<&Value> {
    let inner = effect.as_object()?.values().next()?;
    if let Some(rule) = inner.get("rule") {
        let body = rule.as_object()?.values().next()?;
        return body.get("who").or(Some(body));
    }
    inner.get("affected").or_else(|| inner.get("what"))
}
