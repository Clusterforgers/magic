//! cp2 conditions said in context: a condition on what a step before did is said with that step's player and verb ("If
//! they can't", "If that player does", "If excess damage was dealt this way", "If an instant or sorcery card was
//! milled this way", "If you sacrificed a creature this way"). The writers word the ability with a stand-in condition
//! of one fixed wording in its place, and that wording becomes each wording in context; the player such a condition
//! names is "they" in the step after it.

use crate::compile::read::ability_json::{ability_of, value_of};
use serde_json::{Value, json};

use super::cp2_forms::{cp2_binder, cp2_did, cp2_extend};
use super::selectors::{Form, phrase_text};
use super::triggers::article;
use crate::ability::Ability;
use crate::refs::Selector;

/// Conditions of one fixed wording each that stand in for the conditions said in context, at most two per ability.
const CP2_STAND_INS: [(&str, &str); 2] = [
    (
        r#"{"StartingPlayer":"You"}"#,
        "you were the starting player",
    ),
    (
        r#"{"Compare":{"left":"Chosen","op":"Eq","right":0}}"#,
        "tribute wasn't paid",
    ),
];

/// What another player did, after "if".
const CP2_DID: [&str; 3] = ["they do", "that player does", "the player does"];

/// What another player could not or did not do, after "if".
const CP2_FAILED: [&str; 6] = [
    "they can't",
    "that player can't",
    "the player can't",
    "they don't",
    "that player doesn't",
    "the player doesn't",
];

/// The player such a condition names, as the subject of the clause after it.
const CP2_THEIRS: [&str; 3] = [", that player ", ", the player ", ", that opponent "];

/// The most wordings substituted for one ability.
const CP2_MOST: usize = 256;

/// Adds the wordings of an ability whose conditions name what a step before did, each said in context.
pub(super) fn cp2_context_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Some(mut value) = value_of(ability) else {
        return;
    };
    // A stand-in is a condition the ability does not have already.
    if value.to_string().contains("\"StartingPlayer\"") || value.to_string().contains("\"Chosen\"")
    {
        return;
    }
    let Some(head) = value.as_object().and_then(|map| map.keys().next().cloned()) else {
        return;
    };
    let targets = value[&head].get("targets").cloned().unwrap_or(json!([]));
    let Some(effects) = value[&head]
        .get("effects")
        .and_then(Value::as_array)
        .cloned()
    else {
        return;
    };
    let mut stands: Vec<(Value, &str, Vec<String>)> = Vec::new();
    for (at, effect) in effects.iter().enumerate() {
        let Some(condition) = effect.get("If").and_then(|body| body.get("condition")) else {
            continue;
        };
        let words = cp2_context_texts(condition, &effects[..at], &targets);
        if words.is_empty() {
            continue;
        }
        let index = match stands.iter().position(|(held, ..)| held == condition) {
            Some(found) => found,
            None if stands.len() < CP2_STAND_INS.len() => {
                stands.push((condition.clone(), CP2_STAND_INS[stands.len()].1, words));
                stands.len() - 1
            }
            None => return,
        };
        let Ok(stand_in) = serde_json::from_str::<Value>(CP2_STAND_INS[index].0) else {
            return;
        };
        value[&head]["effects"][at]["If"]["condition"] = stand_in;
    }
    if stands.is_empty() {
        return;
    }
    let Ok(twin) = ability_of(&value) else {
        return;
    };
    let mut out = Vec::new();
    for text in written(&twin) {
        let mut wordings = vec![text];
        for (_, phrase, words) in &stands {
            wordings = wordings
                .iter()
                .filter(|text| text.contains(phrase))
                .flat_map(|text| words.iter().map(move |word| text.replace(phrase, word)))
                .take(CP2_MOST)
                .collect();
        }
        out.extend(wordings);
        if out.len() >= CP2_MOST {
            break;
        }
    }
    cp2_extend(texts, out);
}

/// The wordings of a condition on what a step in `before` did, after "if"; none for any other condition.
pub(super) fn cp2_context_texts(
    condition: &Value,
    before: &[Value],
    targets: &Value,
) -> Vec<String> {
    if let Some((did, player)) = cp2_did(condition, before, targets) {
        return cp2_player_did(did, &player);
    }
    let excess = cp2_excess_texts(condition, before, targets);
    if !excess.is_empty() {
        return excess;
    }
    let this_way = cp2_this_way_texts(condition, before, targets);
    if !this_way.is_empty() {
        return this_way;
    }
    super::cp5_conditions::cp5_context_texts(condition, before, targets)
}

/// "If that player does, they lose 2 life.": the player a condition on what they did names, said "they" in the step
/// after it ("that player loses", "that opponent loses" as "they lose").
pub(super) fn cp2_they_wordings(texts: &[String]) -> Vec<String> {
    let leads: Vec<String> = CP2_DID
        .iter()
        .chain(&CP2_FAILED)
        .flat_map(|word| [format!("If {word}"), format!("if {word}")])
        .collect();
    let mut found = Vec::new();
    for text in texts {
        if !CP2_THEIRS.iter().any(|subject| text.contains(subject)) {
            continue;
        }
        for lead in &leads {
            // The first place the lead ends a clause.
            let Some(end) = text
                .match_indices(lead.as_str())
                .map(|(at, _)| at + lead.len())
                .find(|end| text[*end..].starts_with(", "))
            else {
                continue;
            };
            for subject in CP2_THEIRS {
                let Some((verb, tail)) = text[end..]
                    .strip_prefix(subject)
                    .and_then(|rest| rest.split_once(' '))
                else {
                    continue;
                };
                if let Some(plain) = super::mp1_optional::mp1_plain_verb(verb) {
                    found.push(format!("{}, they {plain} {tail}", &text[..end]));
                }
            }
        }
    }
    found
}

/// "they do", "that player can't", "you can't": whether the player took the step; none for "you do" (the writers word
/// it) or a group of players.
fn cp2_player_did(did: bool, player: &Value) -> Vec<String> {
    // A step you must take and could not: "If you can't", never the refusal "If you don't".
    if player == &json!("You") {
        return if did {
            Vec::new()
        } else {
            vec!["you can't".to_owned()]
        };
    }
    let one = player.get("Target").is_some()
        || player.get("ControllerOf").is_some()
        || ["Triggering", "TriggeringPlayer", "Defending"]
            .iter()
            .any(|name| player == &json!(name));
    if !one {
        return Vec::new();
    }
    let words: &[&str] = if did { &CP2_DID } else { &CP2_FAILED };
    words.iter().map(|word| (*word).to_owned()).collect()
}

/// "excess damage was dealt this way": the excess of the damage step before, said of its one target by its noun.
fn cp2_excess_texts(condition: &Value, before: &[Value], targets: &Value) -> Vec<String> {
    let Some(compare) = condition.get("Compare") else {
        return Vec::new();
    };
    let one_or_more = matches!(
        (
            compare.get("op").and_then(Value::as_str),
            compare.get("right").and_then(Value::as_i64)
        ),
        (Some("Ge"), Some(1)) | (Some("Gt"), Some(0))
    );
    let Some(name) = compare
        .get("left")
        .and_then(|left| left.get("Bound"))
        .and_then(Value::as_str)
    else {
        return Vec::new();
    };
    let Some(("DealDamage", body, _)) = cp2_binder(before, name) else {
        return Vec::new();
    };
    if !one_or_more || body.get("excess").is_none() {
        return Vec::new();
    }
    let mut out = vec!["excess damage was dealt this way".to_owned()];
    // The recipient by its noun, only when the one target can be nothing else.
    let creature = body
        .get("to")
        .and_then(|to| to.get("Target"))
        .and_then(Value::as_u64)
        .and_then(|index| targets.get(usize::try_from(index).ok()?))
        .and_then(|spec| spec.get("what")?.get("Object")?.as_array().cloned())
        .is_some_and(|kind| kind.contains(&json!({ "Type": "Creature" })));
    if creature {
        out.push("excess damage was dealt to that creature this way".to_owned());
    }
    out
}

/// What a step did to the objects it named, as "this way" says it: the participle, the verb, and whether a card (not a
/// permanent) is named.
fn cp2_verb(verb: &str, body: &Value) -> Option<(&'static str, &'static str, bool)> {
    Some(match verb {
        "Mill" => ("milled", "mill", true),
        "Discard" => ("discarded", "discard", true),
        "ExileTop" => ("exiled", "exile", true),
        "Exile" => {
            let card = body
                .get("what")
                .is_some_and(|what| what.get("Target").is_some() || what.get("Bound").is_some());
            ("exiled", "exile", card)
        }
        "Sacrifice" | "SacrificeUpTo" => ("sacrificed", "sacrifice", false),
        "Destroy" => ("destroyed", "destroy", false),
        "Move" if body.get("to") == Some(&json!("Hand")) => ("returned", "return", false),
        _ => return None,
    })
}

/// "a land card was milled this way", "you sacrificed a creature this way": one or more of the objects a step named
/// are of a kind, said with the step's verb.
fn cp2_this_way_texts(condition: &Value, before: &[Value], targets: &Value) -> Vec<String> {
    // One or more of them, or (of one object) exactly one.
    let (name, selector, exactly_one) = if let Some(count) = condition.get("CountOf") {
        let numbers = (
            count.get("op").and_then(Value::as_str),
            count.get("right").and_then(Value::as_i64),
        );
        let held = matches!(
            numbers,
            (Some("Ge" | "Eq"), Some(1)) | (Some("Gt"), Some(0))
        );
        let name = count
            .get("subject")
            .and_then(|subject| subject.get("Bound"));
        match (held, name, count.get("selector")) {
            (true, Some(name), Some(selector)) => (name, selector, numbers.0 == Some("Eq")),
            _ => return Vec::new(),
        }
    } else if let Some(matches) = condition.get("Matches") {
        match (
            matches
                .get("subject")
                .and_then(|subject| subject.get("Bound")),
            matches.get("selector"),
        ) {
            (Some(name), Some(selector)) => (name, selector, false),
            _ => return Vec::new(),
        }
    } else {
        return Vec::new();
    };
    let Some((verb, body, player)) = name.as_str().and_then(|name| cp2_binder(before, name)) else {
        return Vec::new();
    };
    let Some((part, present, card)) = cp2_verb(verb, body) else {
        return Vec::new();
    };
    // Being one of the objects the step named asks nothing more of them.
    let mut preds: Vec<Value> = selector
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|pred| pred != &json!({ "Is": { "Bound": name } }))
        .collect();
    let one = cp2_one_object(body, targets);
    if exactly_one && !one {
        return Vec::new();
    }
    if one && preds.is_empty() && body.get("what") == Some(&json!("This")) {
        return vec![
            format!("~ is {part} this way"),
            format!("~ was {part} this way"),
        ];
    }
    // One object is also "it": "If it was a token", "If you controlled it".
    let mut out = if one {
        cp2_it_texts(&preds).unwrap_or_default()
    } else {
        Vec::new()
    };
    // "you sacrificed": of the objects each player's step named, the ones you controlled.
    let yours = preds
        .iter()
        .position(|pred| pred == &json!({ "ControlledBy": "You" }));
    let you = player == json!("You") || (player == json!("EachPlayer") && yours.is_some());
    if player == json!("EachPlayer")
        && let Some(at) = yours
    {
        preds.remove(at);
    }
    let kinds = if preds == [cp2_any_permanent()] {
        // Any permanent asks nothing of a step that took only permanents: "a permanent", or the step's own noun.
        let own = body
            .get("filter")
            .and_then(|filter| cp2_kind(filter.as_array()?, card));
        std::iter::once("permanent".to_owned()).chain(own).collect()
    } else if preds.is_empty() || Some(&Value::Array(preds.clone())) == body.get("filter") {
        return out;
    } else {
        cp2_kind(&preds, card).into_iter().collect::<Vec<_>>()
    };
    for kind in kinds {
        out.extend(cp2_kind_texts(
            &kind,
            (part, present),
            you,
            verb == "Destroy",
        ));
    }
    out
}

/// "a creature was sacrificed this way", "you sacrificed a creature this way", "a creature card is put into a graveyard
/// this way" (`destroyed`).
fn cp2_kind_texts(
    kind: &str,
    (part, present): (&str, &str),
    you: bool,
    destroyed: bool,
) -> Vec<String> {
    let a = article(kind);
    let mut out = vec![
        format!("{a} {kind} was {part} this way"),
        format!("{a} {kind} is {part} this way"),
        format!("at least one {kind} was {part} this way"),
    ];
    if you {
        out.push(format!("you {part} {a} {kind} this way"));
        out.push(format!("you {present} {a} {kind} this way"));
    }
    if destroyed {
        let card = if kind.ends_with(" card") {
            kind.to_owned()
        } else {
            format!("{kind} card")
        };
        let a = article(&card);
        out.push(format!("{a} {card} is put into a graveyard this way"));
        out.push(format!("{a} {card} was put into a graveyard this way"));
    }
    out
}

/// Any of the permanent types (CR 110.4): a permanent.
fn cp2_any_permanent() -> Value {
    json!({ "AnyOf": [
        { "Type": "Artifact" },
        { "Type": "Battle" },
        { "Type": "Creature" },
        { "Type": "Enchantment" },
        { "Type": "Land" },
        { "Type": "Planeswalker" },
    ] })
}

/// The noun of the kind: "instant or sorcery card" for a card, "creature" or "permanent" for a permanent.
fn cp2_kind(preds: &[Value], card: bool) -> Option<String> {
    let selector: Selector = serde_json::from_value(Value::Array(preds.to_vec())).ok()?;
    let phrase = phrase_text(&selector, Form::Subject)?;
    if card {
        let noun = phrase.strip_suffix(" permanent").unwrap_or(&phrase);
        Some(if noun.ends_with(" card") {
            noun.to_owned()
        } else {
            format!("{noun} card")
        })
    } else {
        Some(phrase)
    }
}

/// Whether the step names one object: ~, one it named before or one target.
fn cp2_one_object(body: &Value, targets: &Value) -> bool {
    match body.get("what") {
        Some(what) if what == &json!("This") || what.get("Bound").is_some() => true,
        Some(what) => what
            .get("Target")
            .and_then(Value::as_u64)
            .and_then(|index| targets.get(usize::try_from(index).ok()?))
            .is_some_and(|spec| {
                spec.get("bounds")
                    .is_none_or(|bounds| bounds.get("max") == Some(&json!(1)))
            }),
        None => false,
    }
}

/// The wordings of the one object a step named as "it": "you controlled it", "it was a token", "that card is a Goblin
/// card"; none for a kind no noun names.
fn cp2_it_texts(preds: &[Value]) -> Option<Vec<String>> {
    if preds == [json!({ "ControlledBy": "You" })] {
        return Some(vec!["you controlled it".to_owned()]);
    }
    let kind = cp2_kind(preds, false)?;
    let a = article(&kind);
    let mut out = vec![format!("it was {a} {kind}"), format!("it's {a} {kind}")];
    // A card it put in another zone is "that card".
    let noun = kind.strip_suffix(" card").unwrap_or(&kind);
    let a = article(noun);
    out.push(format!("that card is {a} {noun} card"));
    out.push(format!("it's {a} {noun} card"));
    Some(out)
}
