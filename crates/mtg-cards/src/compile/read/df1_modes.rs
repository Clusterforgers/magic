//! df1: a mode of a modal ability said in any wording the writers give it as an ability of its own ("• Counter target
//! spell if it's blue."), the other modes in their first wordings. The plain bullets of a mode come from the renderer
//! alone, and the product of every mode's bullets is cut short, so a mode the late writers word differently is said
//! here one mode at a time.

use crate::compile::read::ability_json::value_of;
use serde_json::{Value, json};

use crate::ability::Ability;

/// How many wordings of each mode as an ability of its own the rule says in the mode's place.
const DF1_MODE_TAKE: usize = 24;

/// How many wordings of each of two modes the rule pairs.
const DF1_PAIR_TAKE: usize = 16;

/// The bullet that opens each mode's line.
const BULLET: &str = "\n\u{2022} ";

/// The wordings of a modal ability with its modes said as the writers word each alone: of two modes every pair of
/// their first wordings, of more one mode at a time beside the others' first lines.
pub(super) fn df1_mode_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Some(first) = texts.first().cloned() else {
        return;
    };
    let Some(modes) = modes(ability) else {
        return;
    };
    let mut lines: Vec<String> = first.split(BULLET).map(str::to_owned).collect();
    if lines.len() != modes.len() + 1 {
        return;
    }
    let header = lines.remove(0);
    let alone: Vec<Vec<String>> = modes
        .iter()
        .enumerate()
        .map(|(at, mode)| alone_lines(mode, at + 1 == modes.len(), written))
        .collect();
    let mut more = Vec::new();
    let mut say = |said: &[String]| {
        let text = format!("{header}{BULLET}{}", said.join(BULLET));
        if !texts.contains(&text) && !more.contains(&text) {
            more.push(text);
        }
    };
    if let [one, other] = alone.as_slice() {
        for first in one.iter().take(DF1_PAIR_TAKE) {
            for second in other.iter().take(DF1_PAIR_TAKE) {
                say(&[first.clone(), second.clone()]);
            }
        }
    } else {
        for (at, wordings) in alone.iter().enumerate() {
            for line in wordings {
                let mut said = lines.clone();
                said[at].clone_from(line);
                say(&said);
            }
        }
    }
    texts.extend(more);
}

/// A mode's lines as the writers word it as an ability of its own: one sentence or more on one line, with the period
/// of every line but the last.
fn alone_lines(mode: &Value, last: bool, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let empty = || Value::Array(Vec::new());
    let alone = json!({ "Spell": {
        "targets": mode.get("targets").cloned().unwrap_or_else(empty),
        "effects": mode.get("effects").cloned().unwrap_or_else(empty),
    } });
    let Ok(alone) = serde_json::from_value::<Ability>(alone) else {
        return Vec::new();
    };
    let stop = if last { "" } else { "." };
    written(&alone)
        .into_iter()
        .filter(|wording| !wording.contains('\n'))
        .take(DF1_MODE_TAKE)
        .map(|wording| format!("{}{stop}", wording.trim_end_matches('.')))
        .collect()
}

/// The modes of an ability whose one effect is a choice of modes with no targets of its own.
fn modes(ability: &Ability) -> Option<Vec<Value>> {
    let value = value_of(ability)?;
    let (_, body) = value.as_object()?.iter().next()?;
    if body
        .get("targets")
        .is_some_and(|targets| targets.as_array().is_some_and(|all| !all.is_empty()))
    {
        return None;
    }
    let [effect] = body.get("effects")?.as_array()?.as_slice() else {
        return None;
    };
    let modes = effect.get("Modal")?.get("modes")?.as_array()?;
    (modes.len() >= 2).then(|| modes.clone())
}
