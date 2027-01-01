//! clread16: a step that only keeps a name for one object or player, which no clause says ("When that creature dies this
//! turn, ..." of the target a `Bind` named). The clause is read with the name replaced by what it stands for.
//!
//! Only what stays the same object or player to the end of the ability is replaced: a target, what caused the trigger, the
//! card something became, and their owner. A controller or an attached object is one while nothing in the ability changes
//! who controls or what is attached. A group, a name kept twice and a name read before its step refuse, and so does a name
//! read where the words would mean another object: a target inside an ability with targets of its own, what caused the
//! trigger inside another trigger, anything inside an ability something else has, and a controller or an attached object
//! at a later time.

use serde_json::{Value, json};

/// The words of the data that change who controls something or what is attached to something.
const CHANGES: [&str; 8] = [
    "SetController",
    "ExchangeControl",
    "R6401PassControl",
    "R1012ControlKept",
    "Attach",
    "Unattach",
    "BattlefieldAttached",
    "under",
];

/// The ability with every name of one lasting object replaced by the object; `None` when it keeps no such name.
pub(super) fn unnamed(ability: &Value) -> Option<Value> {
    let moved = CHANGES.iter().any(|word| has_word(ability, word));
    let mut out = ability.clone();
    let mut changed = false;
    replace_in(&mut out, ability, moved, &mut changed)?;
    changed.then_some(out)
}

/// Whether the data has `word` as a variant or a field.
fn has_word(value: &Value, word: &str) -> bool {
    match value {
        Value::String(text) => text == word,
        Value::Array(items) => items.iter().any(|item| has_word(item, word)),
        Value::Object(fields) => fields
            .iter()
            .any(|(key, item)| key == word || has_word(item, word)),
        _ => false,
    }
}

/// Whether `what` is one object or player that stays the same to the end of the ability.
fn lasts(what: &Value, moved: bool) -> bool {
    if let Some(name) = what.as_str() {
        return matches!(name, "Triggering" | "This") || (name == "Attached" && !moved);
    }
    let Some((kind, body)) = single(what) else {
        return false;
    };
    match kind {
        "Target" => body.is_u64(),
        "Arrived" => body
            .get("of")
            .is_some_and(|of| matches!(of.as_str(), Some("This" | "Triggering"))),
        "OwnerOf" => lasts(body, moved),
        "ControllerOf" => !moved && lasts(body, moved),
        _ => false,
    }
}

/// The one variant of a value and its body.
fn single(value: &Value) -> Option<(&str, &Value)> {
    let fields = value.as_object().filter(|fields| fields.len() == 1)?;
    fields.iter().next().map(|(key, body)| (key.as_str(), body))
}

/// The name and the object of a step that only keeps a name for it.
fn kept(step: &Value) -> Option<(String, Value)> {
    let ("Bind", body) = single(step)? else {
        return None;
    };
    let fields = body.as_object().filter(|fields| fields.len() == 2)?;
    Some((
        fields.get("as")?.as_str()?.to_owned(),
        fields.get("what")?.clone(),
    ))
}

/// Whether `what` is who controls a spell the ability counters: it is asked as the spell was last on the stack.
fn countered(what: &Value, whole: &Value) -> bool {
    let Some(of @ Value::Object(_)) = what.get("ControllerOf") else {
        return false;
    };
    match whole {
        Value::Array(items) => items.iter().any(|item| countered(what, item)),
        Value::Object(fields) => fields.iter().any(|(key, item)| {
            (key == "Counter" && item.get("what") == Some(of)) || countered(what, item)
        }),
        _ => false,
    }
}

/// How often `name` is given and read in the data.
fn uses(value: &Value, name: &str) -> (usize, usize) {
    let add = |(given, read): (usize, usize), (g, r): (usize, usize)| (given + g, read + r);
    match value {
        Value::Array(items) => items
            .iter()
            .fold((0, 0), |sum, item| add(sum, uses(item, name))),
        Value::Object(fields) => fields.iter().fold((0, 0), |sum, (key, item)| {
            let here = match (key.as_str(), item.as_str() == Some(name)) {
                ("as" | "rest_as", true) => (1, 0),
                ("Bound", true) => (0, 1),
                _ => (0, 0),
            };
            add(add(sum, here), uses(item, name))
        }),
        _ => (0, 0),
    }
}

/// Whether `what` means another object inside the part `key` of the data with the fields `body`.
fn shifts(key: &str, body: &Value, what: &Value, (gone, fixed): (bool, bool)) -> bool {
    match key {
        "GrantAbility" | "Triggered" | "Activated" | "Static" | "abilities" => true,
        "DelayedTrigger" | "Reflexive" => {
            has_word(what, "Triggering")
                || (has_word(what, "ControllerOf") && !fixed)
                || (has_word(what, "Attached") && !gone)
                || (has_word(what, "Target") && body.get("targets").is_some())
        }
        _ => has_word(what, "Target") && body.get("targets").is_some(),
    }
}

/// Puts `what` in place of the name, or `None` where it would mean another object; `gone` is whether the source is
/// sacrificed as a cost, after which nothing is attached to anything by it, and `fixed` whether who controls it is settled.
fn put(value: &mut Value, name: &Value, what: &Value, gone: (bool, bool)) -> Option<()> {
    if value == name {
        *value = what.clone();
        return Some(());
    }
    match value {
        Value::Array(items) => items
            .iter_mut()
            .try_for_each(|item| put(item, name, what, gone)),
        Value::Object(fields) => fields.iter_mut().try_for_each(|(key, item)| {
            let before = item.clone();
            put(item, name, what, gone)?;
            (*item == before || !shifts(key, item, what, gone)).then_some(())
        }),
        _ => Some(()),
    }
}

/// Replaces the names kept in every list of steps in `value`; `None` when a name is kept twice or read elsewhere than
/// after its step.
fn replace_in(value: &mut Value, whole: &Value, moved: bool, changed: &mut bool) -> Option<()> {
    match value {
        Value::Array(steps) => {
            let mut at = 0;
            while at < steps.len() {
                let Some((name, what)) = kept(&steps[at]).filter(|(_, what)| lasts(what, moved))
                else {
                    replace_in(&mut steps[at], whole, moved, changed)?;
                    at += 1;
                    continue;
                };
                let after: usize = steps[at + 1..].iter().map(|step| uses(step, &name).1).sum();
                if uses(whole, &name) != (1, after) || after == 0 {
                    return None;
                }
                steps.remove(at);
                let bound = json!({ "Bound": name });
                let gone = (has_word(whole, "SacrificeSelf"), countered(&what, whole));
                steps[at..]
                    .iter_mut()
                    .try_for_each(|step| put(step, &bound, &what, gone))?;
                *changed = true;
            }
        }
        Value::Object(fields) => {
            for item in fields.values_mut() {
                replace_in(item, whole, moved, changed)?;
            }
        }
        _ => {}
    }
    Some(())
}

#[cfg(test)]
mod tests {
    //! Goal: a name a silent step keeps is replaced only by what stays the same object, where the words mean that object.

    use rstest::rstest;
    use serde_json::{Value, json};

    use super::unnamed;

    /// An ability whose first step names `what` and whose second is `step`.
    fn named(what: Value, step: Value) -> Value {
        let mut bind = json!({ "Bind": { "as": "x" } });
        bind["Bind"]["what"] = what;
        let mut ability = json!({ "Spell": {} });
        ability["Spell"]["effects"] = Value::Array(vec![bind, step]);
        ability
    }

    /// `step` at the next end step.
    fn later(step: Value) -> Value {
        let mut trigger =
            json!({ "DelayedTrigger": { "when": { "StepBegins": { "step": "End" } } } });
        trigger["DelayedTrigger"]["effects"] = Value::Array(vec![step]);
        trigger
    }

    #[rstest]
    #[case::target(json!({ "Target": 0 }))]
    #[case::cause("Triggering".into())]
    #[case::source("This".into())]
    #[case::attached("Attached".into())]
    #[case::owner(json!({ "OwnerOf": { "Target": 1 } }))]
    #[case::controller(json!({ "ControllerOf": "Triggering" }))]
    #[case::the_card_it_became(json!({ "Arrived": { "of": "This", "zone": "Graveyard" } }))]
    fn clread16_one_object_takes_the_place_of_its_name(#[case] what: Value) {
        let read = unnamed(&named(
            what.clone(),
            json!({ "Tap": { "what": { "Bound": "x" } } }),
        ));
        assert_eq!(
            read,
            Some(json!({ "Spell": { "effects": [{ "Tap": { "what": what } }] } }))
        );
    }

    #[rstest]
    #[case::a_group(json!({ "Each": [{ "Type": "Creature" }] }), json!({ "Tap": { "what": { "Bound": "x" } } }))]
    #[case::another_name(json!({ "Bound": "y" }), json!({ "Tap": { "what": { "Bound": "x" } } }))]
    #[case::never_read(json!({ "Target": 0 }), json!({ "Tap": { "what": "This" } }))]
    #[case::kept_twice(json!({ "Target": 0 }), json!({ "Exile": { "what": { "Bound": "x" }, "as": "x" } }))]
    #[case::the_cause_of_another_trigger("Triggering".into(), later(json!({ "Exile": { "what": { "Bound": "x" } } })))]
    #[case::attached_later("Attached".into(), later(json!({ "Exile": { "what": { "Bound": "x" } } })))]
    #[case::controller_later(json!({ "ControllerOf": { "Target": 0 } }), later(json!({ "Draw": { "who": { "Bound": "x" } } })))]
    #[case::controller_after_a_change(
        json!({ "ControllerOf": { "Target": 0 } }),
        json!({ "Continuous": { "affected": { "Target": 0 }, "mods": [{ "SetController": { "Bound": "x" } }] } })
    )]
    #[case::a_target_beside_its_own(
        json!({ "Target": 0 }),
        json!({ "Reflexive": {
            "targets": [{ "what": "AnyTarget" }],
            "effects": [{ "DealDamage": { "source": { "Bound": "x" }, "to": { "Target": 0 }, "amount": 1 } }]
        } })
    )]
    #[case::in_an_ability_it_gives(
        "This".into(),
        json!({ "Continuous": { "affected": { "Target": 0 }, "mods": [{ "GrantAbility": { "Static": {
            "affected": { "Bound": "x" }, "mods": ["CantBeBlocked"]
        } } }] } })
    )]
    fn clread16_a_name_that_could_mean_another_object_refuses(
        #[case] what: Value,
        #[case] step: Value,
    ) {
        assert_eq!(unnamed(&named(what, step)), None);
    }

    #[rstest]
    #[case::target(json!(["Tap"]), json!({ "Target": 0 }), true)]
    #[case::attached_to_a_sacrificed_source(json!(["SacrificeSelf"]), "Attached".into(), true)]
    #[case::attached_to_one_that_stays(json!(["Tap"]), "Attached".into(), false)]
    fn clread16_at_a_later_time_the_object_named_before_is_meant(
        #[case] cost: Value,
        #[case] what: Value,
        #[case] reads: bool,
    ) {
        let steps = [
            json!({ "Bind": { "what": what, "as": "x" } }),
            later(json!({ "Exile": { "what": { "Bound": "x" } } })),
        ];
        let ability = json!({ "Activated": { "cost": cost, "effects": steps } });
        assert_eq!(unnamed(&ability).is_some(), reads);
    }
}
