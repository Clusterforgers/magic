//! gn1js3: a condition on the cards an earlier step named, as the card says it when the step names one card or is done
//! by its controller: "it" for the one card ("Exile the top card of target player's library. If it's a land card, you
//! gain 1 life.", "If it was a creature card, ..."), "you" for a step the controller does ("If you exiled a land card
//! this way, ...", "If you sacrifice an Island this way, ..."), and the one card's opposite kind said as "Otherwise".

use crate::compile::read::ability_json::value_of;
use crate::seek::Seek as _;
use std::collections::HashSet;

use serde_json::{Value, json};

use crate::ability::Ability;

/// The colors a kind may be alone: "If it's red, ...".
const GN1JS3_COLORS: [&str; 7] = [
    "white",
    "blue",
    "black",
    "red",
    "green",
    "colorless",
    "multicolored",
];

/// A step that names objects a later condition counts: the verb the condition says, whether it names at most one
/// object and whether its controller does it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Gn1js3Step {
    /// "exiled", "sacrificed", "milled".
    verb: &'static str,
    /// The step names one object at most: the top card, one card or the one target.
    one: bool,
    /// The controller does the step ("you sacrifice", "you exiled").
    yours: bool,
}

/// How a rewritten condition names the counted objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gn1js3Style {
    /// "it's a land card".
    ItIs,
    /// "it was a creature card".
    ItWas,
    /// "you exiled a land card this way", "you sacrificed an Island this way".
    YouDid,
    /// "you sacrifice an Island this way".
    YouDo,
}

/// The steps of an ability (also inside other steps) that name what they did for a later step.
fn gn1js3_steps(value: &Value, one_target: bool, out: &mut Vec<Gn1js3Step>) {
    match value {
        Value::Object(map) => {
            for (key, body) in map {
                if body.get("as").is_some() {
                    let one_count = body.get("count").is_none_or(|count| *count == json!(1));
                    let by_you = body.get("who").is_none_or(|who| *who == json!("You"));
                    let step = match key.as_str() {
                        "ExileTop" => Some(Gn1js3Step {
                            verb: "exiled",
                            one: one_count,
                            yours: true,
                        }),
                        "Exile" => Some(Gn1js3Step {
                            verb: "exiled",
                            one: one_target && body.get("what") == Some(&json!({ "Target": 0 })),
                            yours: true,
                        }),
                        "Sacrifice" => Some(Gn1js3Step {
                            verb: "sacrificed",
                            one: one_count,
                            yours: by_you,
                        }),
                        "Mill" => Some(Gn1js3Step {
                            verb: "milled",
                            one: one_count,
                            yours: false,
                        }),
                        _ => None,
                    };
                    out.extend(step);
                }
                gn1js3_steps(body, one_target, out);
            }
        }
        Value::Array(list) => list
            .iter()
            .for_each(|inner| gn1js3_steps(inner, one_target, out)),
        _ => {}
    }
}

/// The words that replace "a land card was exiled this way" in a style, or none.
fn gn1js3_said(article: &str, noun: &str, verb: &str, style: Gn1js3Style) -> Option<String> {
    let color = noun
        .strip_suffix(" card")
        .filter(|kind| GN1JS3_COLORS.contains(kind));
    let what = color.map_or_else(|| format!("{article} {noun}"), str::to_owned);
    match (style, verb) {
        (Gn1js3Style::ItIs, _) => Some(format!("it's {what}")),
        (Gn1js3Style::ItWas, _) => Some(format!("it was {what}")),
        (Gn1js3Style::YouDid, "exiled" | "sacrificed") => {
            Some(format!("you {verb} {article} {noun} this way"))
        }
        (Gn1js3Style::YouDo, "sacrificed") => {
            Some(format!("you sacrifice {article} {noun} this way"))
        }
        _ => None,
    }
}

/// The text with every "If a land card was exiled this way" of the verb said in the style, when there is one; the
/// other wordings of the same condition ("is exiled", "at least one") are left to the text that says it so.
fn gn1js3_rewritten(text: &str, verb: &str, style: Gn1js3Style) -> Option<String> {
    let said_way = format!(" was {verb} this way");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut changed = false;
    while let Some(at) = rest.place_of(&said_way) {
        let end = at + said_way.len();
        let head = &rest[..at];
        let opens = head.rfind("If ").max(head.rfind("if "));
        let said = opens.and_then(|open| {
            let phrase = &head[open + 3..];
            let (article, noun) = phrase.split_once(' ')?;
            if !matches!(article, "a" | "an") || noun.contains(", ") || noun.contains(". ") {
                return None;
            }
            Some((open + 3, gn1js3_said(article, noun, verb, style)?))
        });
        match said {
            Some((start, words)) => {
                out.push_str(&rest[..start]);
                out.push_str(&words);
                changed = true;
            }
            None => out.push_str(&rest[..end]),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    changed.then_some(out)
}

/// The text with the second of two conditions on the one card, its kind denied ("If it's a land card, A. If it's a
/// nonland card, B."), said as "Otherwise, B.".
fn gn1js3_otherwise(text: &str) -> Option<String> {
    for opening in ["If it's ", "If it was "] {
        let Some(at) = text.find(opening) else {
            continue;
        };
        let rest = &text[at + opening.len()..];
        let Some((kind, _)) = rest.cut_once(", ") else {
            continue;
        };
        let bare = kind
            .strip_prefix("an ")
            .or_else(|| kind.strip_prefix("a "))
            .unwrap_or(kind);
        for article in ["a", "an"] {
            let denied = format!(". {opening}{article} non{bare}, ");
            if let Some(found) = text.place_of(&denied) {
                return Some(format!(
                    "{}. Otherwise, {}",
                    &text[..found],
                    &text[found + denied.len()..]
                ));
            }
        }
    }
    None
}

/// Adds the wordings of an ability whose condition counts what an earlier step named, as the card says it when that
/// step names one card ("If it's a land card, ...") or its controller does it ("If you exiled a land card this way").
pub(super) fn gn1js3_named_wordings(ability: &Ability, texts: &mut Vec<String>) {
    if !texts.iter().any(|text| text.contains(" this way")) {
        return;
    }
    let Some(value) = value_of(ability) else {
        return;
    };
    let targets = ability.targets();
    let one_target = targets.len() == 1 && targets.iter().all(|spec| spec.bounds.is_one());
    let mut steps = Vec::new();
    gn1js3_steps(&value, one_target, &mut steps);
    if steps.is_empty() {
        return;
    }
    let mut more = Vec::new();
    for text in texts.iter().filter(|text| text.contains(" this way")) {
        for step in &steps {
            if step.one {
                for style in [Gn1js3Style::ItIs, Gn1js3Style::ItWas] {
                    if let Some(said) = gn1js3_rewritten(text, step.verb, style) {
                        more.extend(gn1js3_otherwise(&said));
                        more.push(said);
                    }
                }
            }
            // Only an exile the text says the controller does is "you exiled".
            let imperative = step.verb != "exiled"
                || (!text.contains(" exiles ") && text.to_lowercase().contains("exile "));
            if step.yours && imperative {
                for style in [Gn1js3Style::YouDid, Gn1js3Style::YouDo] {
                    more.extend(gn1js3_rewritten(text, step.verb, style));
                }
            }
        }
    }
    super::gn1js3_named::gn1js3_add(texts, &more);
}

/// Adds the new texts among `more` to `texts`, each once, in linear time.
pub(super) fn gn1js3_add(texts: &mut Vec<String>, more: &[String]) {
    if more.is_empty() {
        return;
    }
    let fresh: Vec<String> = {
        let mut known: HashSet<&str> = texts.iter().map(String::as_str).collect();
        more.iter()
            .filter(|text| known.insert(text.as_str()))
            .cloned()
            .collect()
    };
    texts.extend(fresh);
}
