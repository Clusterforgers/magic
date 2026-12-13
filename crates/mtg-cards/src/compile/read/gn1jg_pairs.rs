//! gn1jg a source and its one target named together: "Return ~ and another target creature to their owners' hands.",
//! "Shuffle ~ and target creature with a stun counter on it into their owners' libraries.", "Put ~ and target creature
//! on top of their owners' libraries, then those players shuffle their libraries." and "tap ~ and up to one target
//! creature an opponent controls. They don't untap during their controllers' next untap steps."

use serde_json::{Value, json};

use crate::ability::Ability;
use crate::effect::Effect;

/// The steps of the source and of the one target alike, as one step of each: the endings that say them of both.
fn gn1jg_endings(steps: &[Effect]) -> Option<(&'static str, Vec<&'static str>)> {
    let steps = serde_json::to_value(steps).ok()?;
    let steps = steps.as_array()?;
    let of = |subject: Value, step: &Value| -> Option<Value> {
        let (name, body) = step.as_object()?.iter().next()?;
        let mut body = body.clone();
        let key = ["what", "affected"]
            .into_iter()
            .find(|key| body.get(*key) == Some(&subject))?;
        body[key] = json!("X");
        Some(json!({ name: body }))
    };
    let pair = |at: usize| -> Option<Value> {
        let source = of(json!("This"), steps.get(at)?)?;
        let target = of(json!({ "Target": 0 }), steps.get(at + 1)?)?;
        (source == target).then_some(source)
    };
    let first = pair(0)?;
    let rest = match steps.len() {
        2 => None,
        4 => Some(pair(2)?),
        _ => return None,
    };
    let moved = |to: Value| json!({ "Move": { "what": "X", "to": to } });
    let tapped = json!({ "Tap": { "what": "X" } });
    let held = json!({ "Continuous": { "affected": "X", "mods": ["DoesntUntap"], "duration": "NextUntapStep" } });
    match rest {
        None if first == moved(json!("Hand")) => Some(("Return", vec![" to their owners' hands."])),
        None if first == moved(json!({ "Library": { "place": "Shuffled" } })) => {
            Some(("Shuffle", vec![" into their owners' libraries."]))
        }
        Some(rest) if first == tapped && rest == held => Some((
            "Tap",
            vec![". They don't untap during their controllers' next untap steps."],
        )),
        _ => None,
    }
}

/// Adds the wordings of an ability whose steps do one thing to its source and its one target: the wording of a step
/// that names only the target gives the ability's head and the target's words.
pub(super) fn gn1jg_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if !texts.is_empty() {
        return;
    }
    let Some((verb, endings)) = gn1jg_endings(ability.effects()) else {
        return;
    };
    let Ok(untap) =
        serde_json::from_value::<Effect>(json!({ "Untap": { "what": { "Target": 0 } } }))
    else {
        return;
    };
    let Some(probe) = super::r5516_reflexive::r5516_with_steps(ability, &[untap]) else {
        return;
    };
    for text in written(&probe) {
        let Some(at) = text.find("ntap ").filter(|at| *at > 0) else {
            continue;
        };
        let head = &text[..at - 1];
        let capital = text[at - 1..].starts_with('U');
        let Some((phrase, after)) = text[at + "ntap ".len()..].split_once('.') else {
            continue;
        };
        if !phrase.contains("target") {
            continue;
        }
        let verb = if capital {
            verb.to_owned()
        } else {
            verb.to_lowercase()
        };
        let mut sources = vec!["~"];
        // A trigger of the source's own event names it again by a pronoun: "When ~ enters, tap it and ...".
        if !capital {
            sources.push("it");
        }
        for source in sources {
            for ending in &endings {
                let mut said = vec![format!("{head}{verb} {source} and {phrase}{ending}{after}")];
                if verb == "Shuffle" {
                    said.push(format!(
                        "{head}Put {source} and {phrase} on top of their owners' libraries, then those players shuffle their libraries.{after}"
                    ));
                }
                for text in said {
                    if !texts.contains(&text) {
                        texts.push(text);
                    }
                }
            }
        }
    }
}
