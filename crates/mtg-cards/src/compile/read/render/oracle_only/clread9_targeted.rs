//! clread9: "whenever ... becomes the target of ..." with the parts another writer does without (checker only). The
//! permanent is on the battlefield whether the filter says so or not, "a spell or ability" is each kind of object on the
//! stack, and "that creature" and "that spell or ability" are the two objects of the event by whichever name. The words
//! of the kinds of spell and ability no other writer has ("an instant or sorcery spell", "an Aura spell", "an ability")
//! take the place of "a spell or ability".

use serde_json::{Value, json};

use super::w4d_parts::wordings;

/// The kind of object that targets, as the writer of the plain event says it.
const EITHER: &str = "becomes the target of a spell or ability";

/// The wordings of an ability that triggers when something becomes a target.
pub(super) fn worded(value: &Value) -> Vec<String> {
    let mut plain = value.clone();
    let mut kind = None;
    if !event(&mut plain, &mut kind) {
        return Vec::new();
    }
    let Some(steps) = plain.pointer_mut("/Triggered/effects") else {
        return Vec::new();
    };
    names(steps);
    if plain == *value {
        return Vec::new();
    }
    let mut texts = wordings(&plain);
    let spell = "counter that spell.";
    let countered: Vec<String> = texts
        .iter()
        .filter(|text| text.contains(EITHER) && text.matches(spell).count() == 1)
        .map(|text| text.replacen(spell, "counter that spell or ability.", 1))
        .collect();
    texts.extend(countered);
    let Some(kind) = kind else {
        return texts;
    };
    texts
        .iter()
        .filter(|text| text.matches(EITHER).count() == 1)
        .map(|text| text.replacen(EITHER, &format!("becomes the target of {kind}"), 1))
        .collect()
}

/// Gives the event its plain parts and finds the words of the kind that targets; whether it is such an event.
fn event(plain: &mut Value, kind: &mut Option<&'static str>) -> bool {
    let Some(when) = plain.pointer_mut("/Triggered/when") else {
        return false;
    };
    let at = if when.get("Nth").is_some() {
        "/Nth/event/BecomesTarget"
    } else {
        "/BecomesTarget"
    };
    let Some(event) = when.pointer_mut(at) else {
        return false;
    };
    if let Some(what) = event.get_mut("what").and_then(Value::as_array_mut)
        && what.len() > 1
    {
        what.retain(|pred| *pred != json!({"In": "Battlefield"}));
    }
    let Some(by) = event.get_mut("by").and_then(Value::as_array_mut) else {
        return true;
    };
    let abilities = [
        json!({"Ability": "Activated"}),
        json!({"Ability": "Triggered"}),
    ];
    let spells = [json!({"Type": "Instant"}), json!({"Type": "Sorcery"})];
    let either: Vec<Value> = abilities.iter().cloned().chain([json!("Spell")]).collect();
    if by.len() > 1 && by.contains(&json!({"Subtype": "Aura"})) && by.contains(&json!("Spell")) {
        by.retain(|pred| *pred != json!({"Subtype": "Aura"}) && *pred != json!("Spell"));
        *kind = Some("an Aura spell");
        return true;
    }
    by.retain(|pred| {
        let Some(any) = pred.get("AnyOf") else {
            return true;
        };
        if is_any_of(any, &spells) {
            *kind = Some("an instant or sorcery spell");
        } else if is_any_of(any, &abilities) {
            *kind = Some("an ability");
        } else {
            return !is_any_of(any, &either);
        }
        false
    });
    true
}

/// Whether the list holds these and no other, in any order.
fn is_any_of(list: &Value, wanted: &[Value]) -> bool {
    list.as_array()
        .is_some_and(|all| all.len() == wanted.len() && wanted.iter().all(|w| all.contains(w)))
}

/// Names the object that became the target and the spell or ability that targets it as the plain writer reads them.
fn names(value: &mut Value) {
    match value {
        Value::Array(all) => all.iter_mut().for_each(names),
        Value::Object(map) => {
            for (key, each) in map.iter_mut() {
                let step = each.get_mut("what").filter(|_| key == "Counter");
                match step {
                    // What is countered is on the stack: there the one name is the spell or ability.
                    Some(what) if *what == json!("Dealer") => *what = json!("Triggering"),
                    Some(_) => {}
                    None => names(each),
                }
            }
        }
        Value::String(name) if name == "TriggeringFirst" => "Triggering".clone_into(name),
        _ => {}
    }
}
