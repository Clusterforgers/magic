//! cp10: a change of control said as the print says it. The player who gains control is the subject of "gains control
//! of" in the words that name that player: a target player ("Target player gains control of target permanent you
//! control.", "target opponent gains control of all other permanents you control"), the controller of a target ("That
//! permanent's controller gains control of ~.") or an opponent the steps choose for it alone ("An opponent gains
//! control of that permanent."). A change of control of several targets names them as their count says ("Gain control
//! of up to three target creatures.") and the steps after it name them "those creatures" and "they". The writers word
//! the ability with you gaining control of one target; the player's words and the count's take their places.

use crate::compile::read::ability_json::{ability_of, value_of};
use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::selectors::spec_text;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::modify::Modification;
use crate::refs::{Bounds, Ref, Targetable};

/// The most wordings of a twin said again with the player or the count.
const CP10_TWINS: usize = 64;

/// The words of a target's controller, the most specific last.
const CONTROLLERS: [&str; 3] = [
    "its controller",
    "that permanent's controller",
    "that creature's controller",
];

/// The words of one target said again, with the words of several.
const AGAIN: [(&str, &str); 2] = [
    ("that creature", "those creatures"),
    ("that permanent", "those permanents"),
];

/// The verbs of a sentence about one target, with the verbs of several.
const VERBS: [(&str, &str); 4] = [
    ("It gains ", "They gain "),
    ("It gets ", "They get "),
    ("It can't ", "They can't "),
    ("It has ", "They have "),
];

/// Adds the wordings of an ability whose change of control gives an object to another player or takes several targets,
/// when no writer words it.
pub(super) fn cp10_control_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    // Only an ability asked from outside the writers: a writer that splits a group or a condition out of the ability
    // would join the words of each part into words of none.
    if !texts.is_empty() || !super::written_memo::outer() {
        return;
    }
    let mut found = given(ability, written);
    found.extend(several(ability, written));
    texts.add_new(found);
}

/// The one change of control of the ability to a player other than you, outside the abilities it grants: the pointer of
/// the list of steps that holds it, its place there and the player.
fn given_to(value: &Value) -> Option<(String, usize, Value)> {
    let mut found = Vec::new();
    changes(value, "", &mut found);
    let one = found.pop()?;
    found.is_empty().then_some(one)
}

/// Collects the changes of control to a player other than you below `pointer`.
fn changes(value: &Value, pointer: &str, found: &mut Vec<(String, usize, Value)>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if key == "GrantAbility" {
                    continue;
                }
                let here = format!("{pointer}/{key}");
                if key == "effects"
                    && let Some(list) = child.as_array()
                {
                    for (at, step) in list.iter().enumerate() {
                        let new = step
                            .pointer("/Continuous/mods")
                            .and_then(Value::as_array)
                            .and_then(|mods| match mods.as_slice() {
                                [only] => only.get("SetController"),
                                _ => None,
                            });
                        if let Some(new) = new
                            && new != "You"
                        {
                            found.push((here.clone(), at, new.clone()));
                        }
                    }
                }
                changes(child, &here, found);
            }
        }
        Value::Array(list) => {
            for (at, child) in list.iter().enumerate() {
                changes(child, &format!("{pointer}/{at}"), found);
            }
        }
        _ => {}
    }
}

/// The wordings of a change of control to another player: the ability written with you gaining control, its target
/// player dropped or the step that chose the player left out, each "gain control of" said with the player as subject.
fn given(ability: &Ability, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let Some((twin, players)) = twin_given(ability) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for text in written(&twin).into_iter().take(CP10_TWINS) {
        for player in &players {
            if let Some(said) = said_by(&text, player) {
                out.push(said);
            }
        }
    }
    out
}

/// The ability with you gaining control instead of the other player, and the words of that player: a target player's
/// own (the target dropped, the later ones renumbered), a target's controller's, or "an opponent" for an opponent an
/// earlier step chose only for this (that step left out).
fn twin_given(ability: &Ability) -> Option<(Ability, Vec<String>)> {
    let mut value = value_of(ability)?;
    let head = value.as_object()?.keys().next()?.clone();
    let (list, mut at, new) = given_to(&value)?;
    let players = if let Some(index) = new.get("Target").and_then(Value::as_u64) {
        let index = usize::try_from(index).ok()?;
        let spec = ability.targets().get(index)?;
        if !matches!(spec.what, Targetable::Player | Targetable::Opponent)
            || !spec.bounds.is_one()
            || uses(&value, &new) != 1
        {
            return None;
        }
        let words = spec_text(spec)?;
        value[&head]
            .get_mut("targets")?
            .as_array_mut()?
            .remove(index);
        renumber(&mut value, index);
        vec![words]
    } else if new.pointer("/ControllerOf/Target").is_some() {
        CONTROLLERS
            .iter()
            .map(|words| (*words).to_owned())
            .collect()
    } else {
        let name = new.get("Bound").and_then(Value::as_str)?;
        let steps = value.pointer_mut(&list)?.as_array_mut()?;
        let chooser = steps[..at].iter().position(|step| {
            step.get("Choose").is_some_and(|choose| {
                choose.get("from") == Some(&json!("Opponents"))
                    && choose.get("as") == Some(&json!(name))
                    && choose.as_object().is_some_and(|map| map.len() == 2)
            })
        })?;
        steps.remove(chooser);
        at -= 1;
        if uses(&value, &new) != 1 {
            return None;
        }
        vec!["an opponent".to_owned()]
    };
    *value.pointer_mut(&format!("{list}/{at}/Continuous/mods"))? =
        json!([{ "SetController": "You" }]);
    let twin = ability_of(&value).ok()?;
    Some((twin, players))
}

/// How many times the value holds `wanted`.
fn uses(value: &Value, wanted: &Value) -> usize {
    if value == wanted {
        return 1;
    }
    match value {
        Value::Object(map) => map.values().map(|child| uses(child, wanted)).sum(),
        Value::Array(list) => list.iter().map(|child| uses(child, wanted)).sum(),
        _ => 0,
    }
}

/// Every target after the dropped one, one place earlier.
fn renumber(value: &mut Value, dropped: usize) {
    match value {
        Value::Object(map) => {
            if map.len() == 1
                && let Some(Value::Number(number)) = map.get_mut("Target")
                && let Some(index) = number.as_u64()
                && index > dropped as u64
            {
                *number = (index - 1).into();
                return;
            }
            map.values_mut().for_each(|child| renumber(child, dropped));
        }
        Value::Array(list) => list.iter_mut().for_each(|child| renumber(child, dropped)),
        _ => {}
    }
}

/// The wording with its one "gain control of" said with the player as subject: "Gain control of" opening a sentence as
/// "Target player gains control of", and inside one ("then gain control of ~") with the player too.
fn said_by(text: &str, player: &str) -> Option<String> {
    if text.matches("ain control of ").count() != 1 {
        return None;
    }
    if let Some(at) = text.place_of("Gain control of ") {
        let rest = &text[at + "Gain control of ".len()..];
        return Some(format!(
            "{}{} gains control of {rest}",
            &text[..at],
            capital(player)
        ));
    }
    let at = text.place_of("gain control of ")?;
    let rest = &text[at + "gain control of ".len()..];
    Some(format!("{}{player} gains control of {rest}", &text[..at]))
}

/// The wordings of a change of control to you of the one target, of several objects: the ability written with one
/// target, its words said as the count says, and the steps after it naming those objects and their verbs in the
/// plural.
fn several(ability: &Ability, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let [spec] = ability.targets() else {
        return Vec::new();
    };
    let taken = ability.effects().iter().any(|effect| {
        matches!(effect, Effect::Continuous { affected: Ref::Target(0), mods, .. }
            if matches!(mods.as_slice(), [Modification::SetController(Ref::You)]))
    });
    if spec.bounds.is_one() || !taken || !matches!(spec.what, Targetable::Object(_)) {
        return Vec::new();
    }
    let mut one = spec.clone();
    one.bounds = Bounds::default();
    let (Some(many), Some(single)) = (spec_text(spec), spec_text(&one)) else {
        return Vec::new();
    };
    let mut twin = ability.clone();
    let Ok(mut value) = serde_json::to_value(&twin) else {
        return Vec::new();
    };
    let Some(head) = value.as_object().and_then(|map| map.keys().next().cloned()) else {
        return Vec::new();
    };
    let Ok(one_value) = serde_json::to_value(&one) else {
        return Vec::new();
    };
    value[&head]["targets"] = json!([one_value]);
    match serde_json::from_value::<Ability>(value) {
        Ok(changed) => twin = changed,
        Err(_) => return Vec::new(),
    }
    let mut out = Vec::new();
    for text in written(&twin).into_iter().take(CP10_TWINS) {
        if text.matches(&single).count() != 1 {
            continue;
        }
        let mut said = text.swap_once(&single, &many);
        for (one, several) in AGAIN.iter().chain(VERBS.iter()) {
            said = said.replace(one, several);
        }
        out.push(said);
    }
    out
}

/// The text with its first letter in upper case.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
