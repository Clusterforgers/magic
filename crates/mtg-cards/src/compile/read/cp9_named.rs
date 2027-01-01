//! cp9: the steps inside optional steps and payments that name what their ability, its trigger or an earlier step
//! named, in the general rules the printed text follows for them. A reflexive trigger names the object its ability bound
//! for it as the ability names it ("you may pay {3}. When you do, put a +1/+1 counter on that creature", CR 603.12); a
//! card put onto the battlefield attached to the trigger's object is "attached to that creature" (CR 303.4f); a value
//! chosen by a step is said where it is chosen and "that color" or "that type" after it ("If you do, choose a color,
//! then ...", "you may choose a card type. If you do, ..."); a permanent that becomes a copy of the trigger's object
//! copies "that creature" (CR 707.2, 603.10a), and the changes of a copy are said in each of their lists ("except its name
//! is ~, it's legendary in addition to its other types, and it has hexproof and this ability", CR 707.9b).

use crate::compile::read::ability_json::{ability_of, value_of};
use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::copies::{self, Subject};
use crate::ability::Ability;
use crate::effect::{Destination, Effect, ValueKind};
use crate::modify::Modification;
use crate::refs::Ref;

/// Adds the wordings of an ability whose steps name a bound object, the trigger's object or a chosen value in the
/// shapes this module words.
pub(super) fn cp9_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Some(steps) = cp9_steps(ability) else {
        return;
    };
    let mut found = Cp9Found::default();
    cp9_scan(steps, &mut found);
    if found.reflexive {
        cp9_reflexive_named(ability, written, texts);
    }
    if found.attached && matches!(ability, Ability::Triggered { .. }) {
        cp9_attached_to_trigger(ability, written, texts);
    }
    if found.chosen {
        cp9_chosen_values(ability, written, texts);
    }
    let of_trigger = found.copies.iter().any(|(of, _)| cp9_trigger_object(of));
    if of_trigger && matches!(ability, Ability::Triggered { .. }) {
        cp9_trigger_copies(ability, written, texts);
    }
    if let Some((_, except)) = found.copies.iter().find(|(_, except)| !except.is_empty()) {
        cp9_copy_exceptions(except, texts);
    }
}

/// The shapes the steps hold, found without JSON: the cheap test before any twin is made.
#[derive(Default)]
struct Cp9Found<'a> {
    /// A binding right before a reflexive trigger.
    reflexive: bool,
    /// A move onto the battlefield attached to the trigger's object.
    attached: bool,
    /// A color or card type you choose.
    chosen: bool,
    /// The object each copy the source becomes copies, and the changes of the copy.
    copies: Vec<(&'a Ref, &'a [Modification])>,
}

/// The steps of an ability that has steps.
fn cp9_steps(ability: &Ability) -> Option<&[Effect]> {
    match ability {
        Ability::Triggered { effects, .. }
        | Ability::Spell { effects, .. }
        | Ability::Activated { effects, .. } => Some(effects),
        _ => None,
    }
}

/// Marks what the steps and the steps inside them hold.
fn cp9_scan<'a>(steps: &'a [Effect], found: &mut Cp9Found<'a>) {
    for (at, step) in steps.iter().enumerate() {
        match step {
            Effect::Bind { adds: false, .. } => {
                found.reflexive |= matches!(steps.get(at + 1), Some(Effect::Reflexive { .. }));
            }
            Effect::Move {
                to:
                    Destination::BattlefieldAttached {
                        to: Ref::Triggering,
                        transformed: false,
                        under: None,
                        or_stays: false,
                    },
                ..
            } => found.attached = true,
            Effect::ChooseValue {
                who: Ref::You,
                kind: ValueKind::Color | ValueKind::CardType,
                ..
            } => found.chosen = true,
            Effect::BecomeCopy {
                what: Ref::This,
                of,
                except,
                ..
            } => found.copies.push((of, except)),
            Effect::May { effects, .. } | Effect::Reflexive { effects, .. } => {
                cp9_scan(effects, found);
            }
            Effect::Pay { paid, unpaid, .. } => {
                cp9_scan(paid, found);
                cp9_scan(unpaid, found);
            }
            Effect::If {
                then, otherwise, ..
            } => {
                cp9_scan(then, found);
                cp9_scan(otherwise, found);
            }
            _ => {}
        }
    }
}

/// Whether the reference names the trigger's object, as it is or as it last was.
fn cp9_trigger_object(of: &Ref) -> bool {
    match of {
        Ref::Triggering => true,
        Ref::Departed(inner) => **inner == Ref::Triggering,
        _ => false,
    }
}

/// The ability with `change` applied to the body of its JSON; `None` when nothing changed or the result is no ability.
fn cp9_twin(ability: &Ability, change: impl FnOnce(&mut Value) -> bool) -> Option<Ability> {
    let mut value = value_of(ability)?;
    let Value::Object(outer) = &mut *value else {
        return None;
    };
    let body = outer.values_mut().next()?;
    if !change(body) {
        return None;
    }
    ability_of(&value).ok()
}

/// Calls `visit` on every list of steps in the JSON, the inner lists after the outer.
fn cp9_lists(value: &mut Value, visit: &mut impl FnMut(&mut Vec<Value>)) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields.iter_mut() {
                if let Value::Array(steps) = field
                    && ["effects", "paid", "unpaid", "then", "otherwise"].contains(&key.as_str())
                {
                    visit(steps);
                }
                cp9_lists(field, visit);
            }
        }
        Value::Array(items) => {
            for item in items {
                cp9_lists(item, visit);
            }
        }
        _ => {}
    }
}

/// Adds the text unless it is there already.
fn cp9_push(texts: &mut Vec<String>, text: String) {
    if !texts.contains(&text) {
        texts.push(text);
    }
}

/// A reflexive trigger worded with the object its ability bound for it named in its steps as the ability names it: the
/// binding right before "When you do" only carries the trigger's object (or what a step chose) into the reflexive
/// trigger, whose own trigger is the step it follows (CR 603.12).
fn cp9_reflexive_named(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Some(twin) = cp9_twin(ability, |body| {
        let mut unbound = Vec::new();
        cp9_lists(body, &mut |steps| cp9_unbind(steps, &mut unbound));
        let after = body.to_string();
        !unbound.is_empty()
            && unbound.iter().all(|name| {
                !after.contains(&format!("\"Bound\":\"{name}\""))
                    && !after.contains(&format!("\"{name}~"))
            })
    }) else {
        return;
    };
    for text in written(&twin) {
        cp9_push(texts, text);
    }
}

/// The steps with each binding right before a reflexive trigger that reads it taken out and its object named in the
/// reflexive trigger's targets and steps; the names taken out are added to `unbound`.
fn cp9_unbind(steps: &mut Vec<Value>, unbound: &mut Vec<String>) {
    let mut at = 0;
    while at + 1 < steps.len() {
        let pair = steps[at]
            .get("Bind")
            .filter(|bind| bind.get("adds").is_none())
            .and_then(|bind| {
                Some((
                    bind.get("as")?.as_str()?.to_owned(),
                    bind.get("what")?.clone(),
                ))
            });
        if let Some((name, what)) = pair
            && steps[at + 1].get("Reflexive").is_some()
        {
            let bound = json!({ "Bound": name }).to_string();
            let reflexive = steps[at + 1].to_string();
            if reflexive.contains(&bound)
                && let Ok(named) =
                    serde_json::from_str::<Value>(&reflexive.swap_all(&bound, &what.to_string()))
            {
                steps[at + 1] = named;
                steps.remove(at);
                unbound.push(name);
                continue;
            }
        }
        at += 1;
    }
}

/// A card put onto the battlefield attached to the trigger's object: the move onto the plain battlefield, with
/// "attached to that creature" or "attached to it" after its destination (CR 303.4f).
fn cp9_attached_to_trigger(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Some(twin) = cp9_twin(ability, |body| {
        let mut moved = 0;
        cp9_lists(body, &mut |steps| {
            for step in steps.iter_mut() {
                let Some(to) = step.pointer_mut("/Move/to") else {
                    continue;
                };
                if *to == json!({ "BattlefieldAttached": { "to": "Triggering" } }) {
                    *to = json!({ "Battlefield": {} });
                    moved += 1;
                }
            }
        });
        moved == 1
    }) else {
        return;
    };
    for text in written(&twin) {
        if text.matches(CP9_DESTINATION).count() != 1 {
            continue;
        }
        let Some(at) = text
            .find(CP9_DESTINATION)
            .map(|at| at + CP9_DESTINATION.len())
        else {
            continue;
        };
        for host in ["that creature", "it"] {
            cp9_push(
                texts,
                format!("{} attached to {host}{}", &text[..at], &text[at..]),
            );
        }
    }
}

/// The words of a value kind chosen as a step, the predicate the writers word as the value chosen as the source entered,
/// those words and the words that name the value after it is chosen.
fn cp9_chosen_kind(
    kind: &Value,
) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    match kind.as_str()? {
        "Color" => Some((
            "choose a color",
            "ChosenColor",
            "the chosen color",
            "that color",
        )),
        "CardType" => Some((
            "choose a card type",
            "ChosenSubtype",
            "the chosen type",
            "that type",
        )),
        _ => None,
    }
}

/// Where a card put onto the battlefield goes: "attached to ..." follows it.
const CP9_DESTINATION: &str = "to the battlefield";

/// The opening of the steps a payment buys, where the choice of a value is said.
const CP9_IF_YOU_DO: &str = "If you do, ";

/// The one target of a copy twin, named as the trigger's object after it is written.
const CP9_TARGET: &str = "target creature";

/// The scry a chosen value stands in for when it is the step a "you may" offers; no printed ability of these shapes
/// scries seven.
const CP9_STAND_IN: &str = "scry 7";

/// A color or card type you choose as the first step of a payment or a "you may": the steps after it read it as the
/// value chosen as the source entered ("of the chosen color"), then the choice is said where it is made ("If you do,
/// choose a color, then ...", "you may choose a card type. If you do, ...") and the value after it as "that color" or
/// "that type"; "permanents of that color" need no "on the battlefield" (CR 110.1).
fn cp9_chosen_values(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let mut words = None;
    let Some(twin) = cp9_twin(ability, |body| {
        let mut done = false;
        cp9_choice_lists(body, &mut |steps, paid| {
            if done {
                return;
            }
            let Some(choose) = steps.first().and_then(|first| first.get("ChooseValue")) else {
                return;
            };
            if choose.get("who").is_some() {
                return;
            }
            let (Some(kind), Some(name)) = (
                choose.get("kind").and_then(cp9_chosen_kind),
                choose.get("as").and_then(Value::as_str).map(str::to_owned),
            ) else {
                return;
            };
            let read = json!({ "ChosenAs": name }).to_string();
            let rest = Value::Array(steps[1..].to_vec()).to_string();
            if !rest.contains(&read) {
                return;
            }
            let Ok(Value::Array(renamed)) =
                serde_json::from_str::<Value>(&rest.swap_all(&read, &json!(kind.1).to_string()))
            else {
                return;
            };
            *steps = renamed;
            if !paid {
                steps.insert(0, json!({ "Scry": { "count": 7 } }));
            }
            words = Some((kind, paid));
            done = true;
        });
        let after = body.to_string();
        done && !after.contains("\"ChosenAs\"")
    }) else {
        return;
    };
    let Some(((choice, _, chosen, that), paid)) = words else {
        return;
    };
    for text in written(&twin) {
        let said = if paid {
            let Some(at) = text.find(CP9_IF_YOU_DO).map(|at| at + CP9_IF_YOU_DO.len()) else {
                continue;
            };
            format!("{}{choice}, then {}", &text[..at], &text[at..])
        } else {
            if text.matches(CP9_STAND_IN).count() != 1 {
                continue;
            }
            text.replacen(CP9_STAND_IN, choice, 1)
        };
        if !said.contains(chosen) {
            continue;
        }
        let said = said.replace(chosen, that);
        for noun in ["permanents", "permanent"] {
            let long = format!("{noun} of {that} on the battlefield");
            if said.contains(&long) {
                cp9_push(texts, said.swap_all(&long, &format!("{noun} of {that}")));
            }
        }
        cp9_push(texts, said);
    }
}

/// Calls `visit` on the steps a payment of yours buys (`true`) and on the steps of a "you may" of yours (`false`).
fn cp9_choice_lists(value: &mut Value, visit: &mut impl FnMut(&mut Vec<Value>, bool)) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields.iter_mut() {
                let mine = field.get("who").is_none();
                match (key.as_str(), field.as_object_mut()) {
                    ("Pay", Some(pay)) if mine => {
                        if let Some(Value::Array(steps)) = pay.get_mut("paid") {
                            visit(steps, true);
                        }
                    }
                    ("May", Some(may)) if mine => {
                        if let Some(Value::Array(steps)) = may.get_mut("effects") {
                            visit(steps, false);
                        }
                    }
                    _ => {}
                }
                cp9_choice_lists(field, visit);
            }
        }
        Value::Array(items) => {
            for item in items {
                cp9_choice_lists(item, visit);
            }
        }
        _ => {}
    }
}

/// The source becoming a copy of the trigger's object: the copy of the one target, worded by the copy writers, with
/// the target named as the trigger's object, "that creature" (which the checker also reads as "it" and "that card"); the
/// object as it last existed is the creature that left (CR 603.10a).
fn cp9_trigger_copies(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Ability::Triggered { targets, .. } = ability else {
        return;
    };
    if !targets.is_empty() {
        return;
    }
    let Some(twin) = cp9_twin(ability, |body| {
        let mut copies = 0;
        cp9_lists(body, &mut |steps| {
            for step in steps.iter_mut() {
                let Some(of) = step.pointer_mut("/BecomeCopy/of") else {
                    continue;
                };
                if *of == json!("Triggering") || *of == json!({ "Departed": "Triggering" }) {
                    *of = json!({ "Target": 0 });
                    copies += 1;
                }
            }
        });
        if copies != 1 {
            return false;
        }
        body["targets"] = json!([{ "what": { "Object": [{ "Type": "Creature" }] } }]);
        true
    }) else {
        return;
    };
    for text in written(&twin) {
        if text.matches(CP9_TARGET).count() == 1 && !text.contains("targets") {
            cp9_push(texts, text.replacen(CP9_TARGET, "that creature", 1));
        }
    }
}

/// The changes of a copy the source becomes in each of their wordings where a writer said them in one: three or more
/// as a list that names the subject in each part ("except its name is ~, it's legendary in addition to its other types,
/// and it has hexproof and this ability", CR 707.9b).
fn cp9_copy_exceptions(except: &[Modification], texts: &mut Vec<String>) {
    let Some(said) = copies::exceptions_text(except, Subject::It) else {
        return;
    };
    let others: Vec<String> = copies::exceptions_texts(except, Subject::It)
        .into_iter()
        .filter(|other| *other != said)
        .collect();
    if others.is_empty() {
        return;
    }
    let saying: Vec<String> = texts
        .iter()
        .filter(|text| text.contains(&said))
        .cloned()
        .collect();
    for text in saying {
        for other in &others {
            cp9_push(texts, text.swap_once(&said, other));
        }
    }
}
