//! Tokens created last and what happens to them at a later step (checker only): "Create two 1/1 red Elemental creature
//! tokens. They gain haste. Sacrifice them at the beginning of the next end step.", "create a 1/1 red Pirate creature
//! token with menace and haste. Exile it at the beginning of the next end step." The step must act on every token of the
//! creation, and nothing else of the ability may name them.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::w4d_parts::{capitalized, wordings};
use crate::ability::Ability;
use crate::compile::read::ability_json::value_of;

/// The words for the tokens in the sentences after their creation: the subjects and the objects.
struct Names {
    subjects: &'static [&'static str],
    objects: &'static [&'static str],
    gain: &'static str,
}

const ONE: Names = Names {
    subjects: &["It", "That token", "The token"],
    objects: &["it", "that token", "the token"],
    gain: "gains",
};
const SEVERAL: Names = Names {
    subjects: &["They", "Those tokens", "The tokens"],
    objects: &["them", "those tokens", "the tokens"],
    gain: "gain",
};

/// Adds the wordings of an ability whose last effect is a later step that rids the game of the tokens made before it.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Some(value) = value_of(ability) else {
        return;
    };
    let Some(effects) = effects_of(&value) else {
        return;
    };
    let Some((last, before)) = effects.split_last() else {
        return;
    };
    let Some(delayed) = last.get("DelayedTrigger") else {
        return;
    };
    texts.extend(said(&value, before, delayed).unwrap_or_default());
}

/// The abilities whose effects are read.
const BODIES: [&str; 4] = ["Spell", "Triggered", "Activated", "Loyalty"];

fn effects_of(value: &Value) -> Option<&Vec<Value>> {
    let body = BODIES.iter().find_map(|key| value.get(key))?;
    body.get("effects")?.as_array()
}

/// The wordings of the ability with `effects` in place of its own.
fn with_effects(value: &Value, effects: Vec<Value>) -> Vec<String> {
    let mut value = value.clone();
    let Some(body) = BODIES
        .iter()
        .find(|key| value.get(key).is_some())
        .and_then(|key| value.get_mut(key))
        .and_then(Value::as_object_mut)
    else {
        return Vec::new();
    };
    body.insert("effects".to_owned(), Value::Array(effects));
    wordings(&value)
}

fn said(value: &Value, before: &[Value], delayed: &Value) -> Option<Vec<String>> {
    let (made, grant) = match before.split_last()? {
        (grant, made) if grant.get("Continuous").is_some() => (made, Some(grant)),
        _ => (before, None),
    };
    let (creation, first) = made.split_last()?;
    let created = creation.get("CreateToken")?;
    let name = created.get("as")?.as_str()?;
    let token = json!({ "Bound": name });
    let names = if is_one(value, created)? {
        &ONE
    } else {
        &SEVERAL
    };
    // The creation without its name says the same; a name used by any step before it is another thing.
    let mut plain = creation.clone();
    plain.get_mut("CreateToken")?.as_object_mut()?.remove("as");
    let bound = json!(name).to_string();
    if plain.to_string().contains(&bound)
        || first.iter().any(|step| step.to_string().contains(&bound))
    {
        return None;
    }
    let mut lead = first.to_vec();
    lead.push(plain);
    let gained = match grant {
        Some(grant) => Some(gained(grant, &token)?),
        None => None,
    };
    let verb = verb(delayed, &token)?;
    let when = later_step(delayed.get("when")?)?;
    let mut texts = Vec::new();
    for text in with_effects(value, lead) {
        // "Activate only as a sorcery." stays the last sentence.
        let (made, limit) = match text.place_of(" Activate only ") {
            Some(at) => text.split_at(at),
            None => (text.as_str(), ""),
        };
        if !made.ends_with('.') {
            continue;
        }
        let made: Vec<String> = match &gained {
            Some(gained) => names
                .subjects
                .iter()
                .map(|subject| format!("{made} {subject} {} {gained}.", names.gain))
                .collect(),
            None => vec![made.to_owned()],
        };
        for made in &made {
            for object in names.objects {
                texts.push(format!(
                    "{made} {} {object} {when}.{limit}",
                    capitalized(verb)
                ));
                texts.push(format!(
                    "{made} {}, {verb} {object}.{limit}",
                    capitalized(when)
                ));
            }
        }
    }
    Some(texts)
}

/// Whether the creation makes one token; `None` for a copy of what may be several objects.
fn is_one(value: &Value, created: &Value) -> Option<bool> {
    if let Some(of) = created.pointer("/token/CopyOf/of") {
        let single = *of == "This" || *of == "Triggering" || *of == "Attached";
        let target = of.get("Target").is_some() && !value.to_string().contains("\"bounds\"");
        (single || target).then_some(())?;
    }
    Some(created.get("count").is_none_or(|count| *count == 1))
}

/// "haste", "haste until end of turn": the one keyword the step after the creation grants the tokens.
fn gained(grant: &Value, token: &Value) -> Option<&'static str> {
    let same = |duration: &str| {
        *grant
            == json!({"Continuous": {
                "affected": token, "mods": [{"AddKeyword": "Haste"}], "duration": duration
            }})
    };
    if same("Forever") {
        return Some("haste");
    }
    same("UntilEndOfTurn").then_some("haste until end of turn")
}

/// What the later step does to all the tokens; `None` when it does more, or leaves some of them.
fn verb(delayed: &Value, token: &Value) -> Option<&'static str> {
    let known = ["when", "effects"];
    if delayed
        .as_object()?
        .keys()
        .any(|key| !known.contains(&key.as_str()))
    {
        return None;
    }
    let [effect] = delayed.get("effects")?.as_array()?.as_slice() else {
        return None;
    };
    let named = json!([{ "Is": token }]);
    if *effect == json!({"Sacrifice": {"filter": named, "count": {"Count": named}}}) {
        return Some("sacrifice");
    }
    if *effect == json!({"Exile": {"what": token}}) {
        return Some("exile");
    }
    (*effect == json!({"Destroy": {"what": token}})).then_some("destroy")
}

/// "at the beginning of the next end step", "at the beginning of your next upkeep", "at end of combat".
fn later_step(when: &Value) -> Option<&'static str> {
    let step = when.get("StepBegins")?;
    let yours = match step.get("whose") {
        None => false,
        Some(whose) if *whose == "EachPlayer" => false,
        Some(whose) if *whose == "You" => true,
        Some(_) => return None,
    };
    Some(match (step.get("step")?.as_str()?, yours) {
        ("End", false) => "at the beginning of the next end step",
        ("End", true) => "at the beginning of your next end step",
        ("Upkeep", false) => "at the beginning of the next upkeep",
        ("Upkeep", true) => "at the beginning of your next upkeep",
        ("Cleanup", false) => "at the beginning of the next cleanup step",
        ("EndCombat", false) => "at end of combat",
        _ => return None,
    })
}
