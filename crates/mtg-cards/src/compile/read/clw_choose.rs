//! clw: one target chosen before the steps a quality of it picks: "choose target creature an opponent controls. If it's
//! tapped, put a stun counter on it. Otherwise, tap it." The writers word the ability with a step on the target before
//! the choice and a stand-in for the condition, so the steps name the target as "it" does; the step's sentence becomes
//! the choice and the stand-in the quality.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use crate::ability::Ability;

/// The stand-in condition, with its words.
const STAND_IN: (&str, &str) = (r#"{"Monarch":"You"}"#, "if you're the monarch, ");

/// The steps that stand for the choice, with the word each opens with: the first the ability does not take itself.
const CHOICES: [(&str, &str); 3] = [("Tap", "tap "), ("Untap", "untap "), ("Exile", "exile ")];

/// Adds the wordings of an ability whose one step is a choice by a quality of its one target.
pub(super) fn clw_choose_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if !super::written_memo::outer() || super::written_memo::in_parts() {
        return;
    }
    for text in chosen(ability, written).unwrap_or_default() {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// [`clw_choose_wordings`]; `None` for an ability of another shape.
fn chosen(ability: &Ability, written: fn(&Ability) -> Vec<String>) -> Option<Vec<String>> {
    let value = serde_json::to_value(ability).ok()?;
    let head = ["Spell", "Triggered", "Activated", "Loyalty"]
        .into_iter()
        .find(|head| value.get(head).is_some())?;
    let body = &value[head];
    let [_] = body.get("targets")?.as_array()?.as_slice() else {
        return None;
    };
    let [step] = body.get("effects")?.as_array()?.as_slice() else {
        return None;
    };
    let choice = step.get("If")?;
    let condition = choice.get("condition")?;
    let matches = condition.get("Matches")?;
    let target = json!({ "Target": 0 });
    if matches.get("subject")? != &target || value.to_string().contains("Monarch") {
        return None;
    }
    let qualities = super::cp7_conditions::cp7_words(condition, &[], body.get("targets")?, ability)
        .into_iter()
        .filter(|words| words.starts_with("it's ") || words.starts_with("it has "));
    let qualities: Vec<String> = qualities.collect();
    let steps = choice.to_string();
    let (stand, verb) = CHOICES
        .into_iter()
        .find(|(step, _)| !steps.contains(&format!("\"{step}\"")))?;
    let mut twin = value.clone();
    let mut stood = step.clone();
    stood["If"]["condition"] = serde_json::from_str::<Value>(STAND_IN.0).ok()?;
    twin[head]["effects"] = json!([{ stand: { "what": target } }, stood]);
    let twin = serde_json::from_value::<Ability>(twin).ok()?;
    let mut found = Vec::new();
    for text in written(&twin) {
        let Some((before, after)) = said_after_choice(&text, verb) else {
            continue;
        };
        for quality in &qualities {
            found.push(format!("{before}. If {quality}, {after}"));
        }
    }
    Some(found)
}

/// The text up to the stand-in's sentence with its step said as a choice, and what follows the stand-in; `None` when the
/// text puts them another way or names the target again after the choice.
fn said_after_choice<'a>(text: &'a str, verb: &str) -> Option<(String, &'a str)> {
    let lower = text.to_lowercase();
    let at = lower.place_of(&format!(". {}", STAND_IN.1))?;
    let after = text.get(at + 2 + STAND_IN.1.len()..)?;
    let before = text.get(..at)?;
    if after.to_lowercase().contains("target ") || after.contains("monarch") {
        return None;
    }
    let step = lower.get(..at)?.rfind(verb)?;
    let opens = before.get(step..=step)?;
    let choose = if opens == opens.to_uppercase() {
        "Choose "
    } else {
        "choose "
    };
    let phrase = before.get(step + verb.len()..)?;
    (phrase.contains("target ") && !phrase.contains(". "))
        .then(|| (format!("{}{choose}{phrase}", &before[..step]), after))
}
