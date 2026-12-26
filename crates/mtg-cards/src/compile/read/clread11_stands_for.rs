//! Steps worded through a shape the other writers know: the ability is written with a plain step in the place of its own,
//! and the words of that step are exchanged for the printed ones, so every event, condition and later step reads as it
//! does anywhere else.
//!
//! - Counters distributed among targets (`Amount::Divided` with a `divide` amount, CR 601.2d) stand as as many counters on
//!   each target: "distribute four +1/+1 counters among any number of target creatures".
//! - Any number of permanents attached without targeting may be none: "you may attach any number of Equipment you
//!   control to it".
//! - A shield on the damage of a chosen source is said in either voice: "all damage a source of your choice would deal
//!   this turn" and "all damage that would be dealt this turn by a source of your choice".
//! - A creature kept from blocking while the attacking player has as many permanents of a kind "can't block unless you
//!   control more lands than attacking player".

use crate::seek::Seek as _;
use serde_json::{Map, Value, json};

use super::amounts::count_word;
use super::selectors::{Form, phrase_text};
use crate::ability::Ability;
use crate::refs::Selector;

/// The number of targets the plain step has, and its words.
const PLAIN: (u32, &str) = (2, "up to two target ");

/// Adds the wordings of an ability with such a step.
pub(super) fn clread11_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let whole = value.to_string();
    let mut made = Vec::new();
    if whole.contains("\"Attach\"") {
        // The host the trigger or the sentence before named is "it".
        let hosts: Vec<_> = texts.iter().filter_map(|text| to_it(text)).collect();
        made.extend(texts.iter().chain(&hosts).filter_map(|text| may(text)));
        made.extend(hosts);
    }
    if whole.contains("\"Shield\"") {
        made.extend(texts.iter().filter_map(|text| other_voice(text)));
    }
    made.extend(outnumbered(&value));
    if whole.matches("\"Divided\"").count() == 1 && whole.matches("\"divide\"").count() == 1 {
        distributed(&value, written, &mut made);
    }
    for text in made {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// "Prevent all damage a source of your choice would deal to you this turn" with the source at its end, and "that damage
/// is dealt to you instead" with the source as the one that deals it.
fn other_voice(text: &str) -> Option<String> {
    if let Some((before, rest)) = text.cut_once("revent all damage a") {
        let (source, rest) = rest.cut_once(" would deal")?;
        let (to, after) = rest.cut_once(" this turn")?;
        let plain = source.ends_with("source of your choice") && !source.contains(". ");
        let said = to.is_empty() || (to.starts_with(" to ") && !to.contains(". "));
        return (plain && said).then(|| {
            format!(
                "{before}revent all damage that would be dealt{to} this turn by a{source}{after}"
            )
        });
    }
    let (before, after) = text.cut_once("that damage is dealt to you instead")?;
    before
        .contains("he next time a")
        .then(|| format!("{before}that source deals that damage to you instead{after}"))
}

/// "~ can't block unless you control more creatures than attacking player.": on another player's turn, with as many or
/// more under the player whose turn it is.
fn outnumbered(value: &Value) -> Option<String> {
    let rule = value.get("Static")?.as_object()?;
    if rule.get("affected")? != "This" || rule.get("mods")? != &json!(["CantBlock"]) {
        return None;
    }
    let left = value.pointer("/Static/condition/All/0/Compare/left/Count/0")?;
    let kind = |who: &str| json!({ "Count": [left, { "ControlledBy": who }] });
    let condition = json!({ "All": [
        { "Compare": { "left": kind("ActivePlayer"), "op": "Ge", "right": kind("You") } },
        { "Not": "YourTurn" },
    ] });
    if rule.get("condition")? != &condition || rule.len() != 3 {
        return None;
    }
    let kind: Selector = serde_json::from_value(json!([left])).ok()?;
    let kind = phrase_text(&kind, Form::Targets)?;
    Some(format!(
        "~ can't block unless you control more {kind} than attacking player."
    ))
}

/// The wordings of an ability that distributes counters among its targets.
fn distributed(value: &Value, written: fn(&Ability) -> Vec<String>, made: &mut Vec<String>) {
    let mut plain = value.clone();
    let Some(among) = scoped(&mut plain, &mut on_each_target) else {
        return;
    };
    let Ok(plain) = serde_json::from_value::<Ability>(plain) else {
        return;
    };
    for text in written(&plain) {
        if text.matches(PLAIN.1).count() != 1 {
            continue;
        }
        for among in &among {
            made.extend(distributing(&text, among));
        }
    }
}

/// "Put four +1/+1 counters on each of up to two target creatures" as "Distribute four +1/+1 counters among" so many.
fn distributing(text: &str, among: &str) -> Option<String> {
    let (before, after) = text.cut_once(&format!(" counters on each of {}", PLAIN.1))?;
    let at = before.rfind("ut ")?.checked_sub(1)?;
    let (head, put) = (before.get(..at)?, before.get(at..)?);
    let verb = match put.get(..4)? {
        "Put " => "Distribute",
        "put " => "distribute",
        _ => return None,
    };
    let counters = put.get(4..)?;
    // "four +1/+1", "X +1/+1": a number and a kind, and nothing of another step.
    (counters.split(' ').count() == 2)
        .then(|| format!("{head}{verb} {counters} counters among {among} target {after}"))
}

/// Makes the step of the scope that distributes counters put the whole number on each of the plain targets; what the
/// print calls the number of targets it had.
fn on_each_target(scope: &mut Map<String, Value>) -> Option<Vec<String>> {
    let targets = scope.get_mut("targets")?.as_array_mut()?;
    let at = targets
        .iter()
        .position(|spec| spec.get("divide").is_some())?;
    let spec = targets.get_mut(at)?.as_object_mut()?;
    let total = spec.remove("divide")?;
    let among = how_many(spec.get("bounds")?, &total)?;
    spec.insert("bounds".to_owned(), json!({ "min": 0, "max": PLAIN.0 }));
    let on = json!({ "Target": at });
    step(
        scope.get_mut("effects")?.as_array_mut()?,
        &mut |list, place| {
            let put = list.get_mut(place)?.get_mut("PutCounters")?;
            if put.get("on") != Some(&on) || put.get("count")? != "Divided" {
                return None;
            }
            put.as_object_mut()?
                .insert("count".to_owned(), total.clone())
        },
    )?;
    Some(among)
}

/// The words for the number of targets among which `total` is distributed: every target gets at least one, so as many
/// targets as counters are any number of them.
fn how_many(bounds: &Value, total: &Value) -> Option<Vec<String>> {
    let fields = bounds.as_object()?;
    if fields.keys().any(|key| key != "min" && key != "max") {
        return None;
    }
    let most = fields.get("max").unwrap_or(&Value::Null);
    let word = |count: u64| count_word(u32::try_from(count).ok()?);
    match fields.get("min").and_then(Value::as_u64)? {
        0 => {
            let mut said = Vec::new();
            if most.is_null() || most == total {
                said.push("any number of".to_owned());
            }
            if let Some(count) = most.as_u64() {
                said.push(format!("up to {}", word(count)?));
            }
            Some(said).filter(|said| !said.is_empty())
        }
        1 => match most.as_u64()? {
            2 => Some(vec!["one or two".to_owned()]),
            3 => Some(vec!["one, two, or three".to_owned()]),
            _ => None,
        },
        _ => None,
    }
}

/// "When ~ enters, attach any number of Equipment you control to ~." with "it" for the permanent just named.
fn to_it(text: &str) -> Option<String> {
    let (before, steps) = text.cut_once("ttach any number of ")?;
    let named = before.contains('~') && !before.contains("target") && !before.contains(". ");
    (named && steps.matches(" to ~").count() == 1).then(|| {
        format!(
            "{before}ttach any number of {}",
            steps.swap_once(" to ~", " to it")
        )
    })
}

/// "Attach any number of Equipment" as "You may attach any number of Equipment": none is a choice too.
fn may(text: &str) -> Option<String> {
    let at = text.place_of("ttach any number of ")? + "ttach".len();
    let start = text.get(..at)?.rfind([' ', '\n']).map_or(0, |at| at + 1);
    let (head, verb, rest) = (text.get(..start)?, text.get(start..at)?, text.get(at..)?);
    if head.ends_with("you may ") || head.ends_with("You may ") {
        return None;
    }
    let first = verb.chars().next()?;
    let said = if first.is_uppercase() {
        "You may"
    } else {
        "you may"
    };
    let verb = format!("{}{}", first.to_lowercase(), verb.get(first.len_utf8()..)?);
    Some(format!("{head}{said} {verb}{rest}"))
}

/// Runs `change` on the first part of an ability that announces targets of its own and takes the change: the ability, a
/// mode, a reflexive or a delayed trigger.
fn scoped<T>(
    value: &mut Value,
    change: &mut dyn FnMut(&mut Map<String, Value>) -> Option<T>,
) -> Option<T> {
    match value {
        Value::Object(fields) => {
            if fields.get("effects").is_some_and(Value::is_array)
                && let Some(done) = change(fields)
            {
                return Some(done);
            }
            fields
                .iter_mut()
                .filter(|(key, _)| !INNER.contains(&key.as_str()))
                .find_map(|(_, inner)| scoped(inner, change))
        }
        Value::Array(list) => list.iter_mut().find_map(|inner| scoped(inner, change)),
        _ => None,
    }
}

/// Steps that hold steps of the same scope: they announce no targets.
const INNER: [&str; 4] = ["May", "If", "Pay", "RepeatEach"];

/// The first answer `visit` gives for a list of steps of the scope and a place in it.
fn step<T>(
    list: &mut Vec<Value>,
    visit: &mut dyn FnMut(&mut Vec<Value>, usize) -> Option<T>,
) -> Option<T> {
    for place in 0..list.len() {
        if let Some(found) = visit(list, place) {
            return Some(found);
        }
        let inner = list
            .get_mut(place)
            .and_then(Value::as_object_mut)
            .and_then(|step| {
                step.iter_mut()
                    .find(|(key, _)| INNER[..2].contains(&key.as_str()))
            })
            .and_then(|(_, fields)| fields.as_object_mut());
        for (key, steps) in inner.into_iter().flatten() {
            if (key == "effects" || key == "then")
                && let Some(steps) = steps.as_array_mut()
                && let Some(found) = step(steps, visit)
            {
                return Some(found);
            }
        }
    }
    None
}
