//! cp5 steps that follow what a step before did, written as printed whatever that step was. The print follows one
//! rule: a reflexive trigger after any step is "When you do," after that step's sentence (CR 603.12), also after a step
//! of any number ("you may discard any number of cards. When you do, up to that many target creatures each get
//! -2/-2"), and the translators' shapes of "you did it" around it (`Performed`, one or more of what the step bound,
//! all of a step of a number, the bound objects named again) are the trigger alone; and another player's refusal of
//! their optional step is "If they don't" or "If that player doesn't" before any list of steps.

use crate::compile::read::ability_json::{ability_of, value_of};
use crate::seek::Seek as _;
use std::cell::Cell;

use serde_json::{Value, json};

use crate::ability::Ability;
use crate::effect::Effect;

thread_local! {
    /// Whether this writer is writing an ability now: the forms it writes are not written in forms again.
    static CP5_WRITING: Cell<bool> = const { Cell::new(false) };
}

/// Ends this writer's turn, also when a writer panics.
struct Cp5Done;

impl Drop for Cp5Done {
    fn drop(&mut self) {
        CP5_WRITING.set(false);
    }
}

/// The most wordings this writer adds for one ability.
const CP5_MOST: usize = 256;

/// The most wordings of the steps before a reflexive trigger taken.
const CP5_HEADS: usize = 16;

/// Adds the wordings of an ability with a reflexive trigger or a step on what a step before did that no other writer
/// words: the ability and cp2's forms of it, each with "When you do" after any step and another player's refusal said
/// in its words.
pub(super) fn cp5_reflexive_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if CP5_WRITING.get()
        || !texts.is_empty()
        || !ability
            .effects()
            .iter()
            .any(|effect| matches!(effect, Effect::If { .. } | Effect::Reflexive { .. }))
    {
        return;
    }
    CP5_WRITING.set(true);
    let _done = Cp5Done;
    let mut forms = vec![ability.clone()];
    forms.extend(super::cp2_forms::cp2_normals(ability));
    let mut out = Vec::new();
    for form in &forms {
        let normal = cp5_normal(form);
        let shape = normal.as_ref().unwrap_or(form);
        if normal.is_some() {
            out.extend(cp5_refusals(shape, written(shape)));
        }
        out.extend(cp5_when_you_do(shape, written));
        if out.len() >= CP5_MOST {
            break;
        }
    }
    super::cp2_forms::cp2_extend(texts, out);
}

/// The ability with each step on what the step before did in the shapes the writers word: a reflexive trigger after a
/// step you did as the trigger alone, and another player's refusal of their optional step as `Not(Performed)`; `None`
/// when it has those shapes already.
fn cp5_normal(ability: &Ability) -> Option<Ability> {
    let original = value_of(ability)?;
    let head = original.as_object()?.keys().next()?.clone();
    let mut effects = original[&head].get("effects")?.as_array()?.clone();
    let mut changed = false;
    for at in 1..effects.len() {
        let (before, after) = effects.split_at_mut(at);
        if let Some(reflexive) = cp5_reflexive_after(before, &after[0]) {
            after[0] = reflexive;
            changed = true;
        } else if let Some(refused) = cp5_refused(before, &after[0]) {
            after[0] = refused;
            changed = true;
        }
    }
    changed.then_some(())?;
    let mut value = original.clone();
    value[&head]["effects"] = Value::Array(effects);
    ability_of(&value).ok()
}

/// The reflexive trigger an `If` holds when its condition says the step before was done: `Performed` after an optional
/// step or a payment, one or more of what the step bound, or all of a step of a number; a `Bind` before the trigger
/// that names the step's objects again is the step's own name.
fn cp5_reflexive_after(before: &[Value], effect: &Value) -> Option<Value> {
    let body = effect.get("If")?;
    if body
        .get("otherwise")
        .and_then(Value::as_array)
        .is_some_and(|list| !list.is_empty())
    {
        return None;
    }
    let then = body.get("then")?.as_array()?;
    let (reflexive, alias) = match then.as_slice() {
        [reflexive] => (reflexive, None),
        [bind, reflexive] => {
            let bind = bind.get("Bind")?;
            let source = bind.get("what")?.get("Bound")?.as_str()?;
            (reflexive, Some((bind.get("as")?.as_str()?, source)))
        }
        _ => return None,
    };
    reflexive.get("Reflexive")?;
    let condition = body.get("condition")?;
    let last = before.last()?;
    let did = if condition == &json!("Performed") {
        last.get("May").is_some() || last.get("Pay").is_some()
    } else {
        let (name, op, right) = cp5_count(condition)?;
        let binder = cp5_binder(last, name)?;
        // A step of a fixed number is done when all of it is (Yathan Roadwatcher's ruling); one of any number is done
        // when one or more is.
        let fixed = binder.get("count").map_or(Some(1), Value::as_i64);
        match (op, right) {
            ("Ge", 1) | ("Gt", 0) => fixed.is_none_or(|count| count == 1),
            ("Eq" | "Ge", count) => count > 1 && fixed == Some(count),
            _ => false,
        }
    };
    did.then_some(())?;
    let mut reflexive = reflexive.clone();
    if let Some((alias, source)) = alias {
        cp5_rename(&mut reflexive, alias, source);
    }
    Some(reflexive)
}

/// The name, comparison and number of a count of what a step bound: `CountOf` of the name with no qualities, or the
/// amount of them compared.
fn cp5_count(condition: &Value) -> Option<(&str, &str, i64)> {
    if let Some(count) = condition.get("CountOf") {
        (count.get("selector")? == &json!([])).then_some(())?;
        return Some((
            count.get("subject")?.get("Bound")?.as_str()?,
            count.get("op")?.as_str()?,
            count.get("right")?.as_i64()?,
        ));
    }
    let compare = condition.get("Compare")?;
    let counted = compare.get("left")?.get("CountOf")?;
    (counted.get("filter")? == &json!([])).then_some(())?;
    Some((
        counted.get("of")?.get("Bound")?.as_str()?,
        compare.get("op")?.as_str()?,
        compare.get("right")?.as_i64()?,
    ))
}

/// The body of the step that bound `name`: the step itself, or the last step of the optional step it is.
fn cp5_binder<'a>(step: &'a Value, name: &str) -> Option<&'a Value> {
    let (verb, body) = step.as_object()?.iter().next()?;
    if body.get("as").and_then(Value::as_str) == Some(name) {
        return Some(body);
    }
    (verb == "May").then_some(())?;
    let inner = body.get("effects")?.as_array()?.last()?;
    let inner = inner.as_object()?.values().next()?;
    (inner.get("as").and_then(Value::as_str) == Some(name)).then_some(inner)
}

/// Every `Bound` of `alias` in the value named `source` instead.
fn cp5_rename(value: &mut Value, alias: &str, source: &str) {
    match value {
        Value::Object(map) => {
            if map.len() == 1 && map.get("Bound").and_then(Value::as_str) == Some(alias) {
                map.insert("Bound".to_owned(), json!(source));
                return;
            }
            for inner in map.values_mut() {
                cp5_rename(inner, alias, source);
            }
        }
        Value::Array(items) => {
            for item in items {
                cp5_rename(item, alias, source);
            }
        }
        _ => {}
    }
}

/// `Not(Performed)` for a step on none of what another player's optional step bound ("that player may sacrifice a
/// creature. If they don't, ..."); the writers word another player's refusal of their own step.
fn cp5_refused(before: &[Value], effect: &Value) -> Option<Value> {
    let body = effect.get("If")?;
    let (name, op, right) = cp5_count(body.get("condition")?)?;
    matches!((op, right), ("Eq" | "Le", 0) | ("Lt", 1)).then_some(())?;
    let may = before.last()?.get("May")?;
    let who = may.get("who")?;
    (who != &json!("You")).then_some(())?;
    let inner = may.get("effects")?.as_array()?;
    let [step] = inner.as_slice() else {
        return None;
    };
    let step = step.as_object()?.values().next()?;
    (step.get("as").and_then(Value::as_str) == Some(name)).then_some(())?;
    let mut refused = effect.clone();
    refused["If"]["condition"] = json!({ "Not": "Performed" });
    Some(refused)
}

/// The wordings with another player's refusal also said by the player's noun: "If that player doesn't, ...".
fn cp5_refusals(ability: &Ability, wordings: Vec<String>) -> Vec<String> {
    let theirs = ability
        .effects()
        .iter()
        .any(|effect| matches!(effect, Effect::May { who, .. } if *who != crate::refs::Ref::You));
    let mut out = Vec::new();
    for text in wordings {
        if theirs && text.contains("If they don't, ") {
            for noun in ["that player doesn't", "the player doesn't"] {
                out.push(text.swap_all("If they don't, ", &format!("If {noun}, ")));
            }
        }
        out.push(text);
    }
    out
}

/// "S. When you do, T.": an ability whose last step is a reflexive trigger with no intervening "if", as the wordings of
/// the steps before and those of the trigger's steps (CR 603.12); the step before of any number also as "you may ...
/// one or more", and an amount of what it bound as "that many".
fn cp5_when_you_do(ability: &Ability, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let Some((
        Effect::Reflexive {
            targets,
            effects: steps,
            condition: None,
        },
        before,
    )) = ability.effects().split_last()
    else {
        return Vec::new();
    };
    if before.is_empty() || cp5_restricted(ability) {
        return Vec::new();
    }
    let Some(head) = super::r5516_reflexive::r5516_with_steps(ability, before) else {
        return Vec::new();
    };
    // "that many": the amount of what the step before bound, said as X while written.
    let mut trigger = (targets.clone(), steps.clone());
    let mut many = false;
    if let (Some(name), Ok(mut value)) = (cp5_bound_name(before), serde_json::to_value(&trigger))
        && !value.to_string().contains("\"X\"")
        && cp5_x(&mut value, &name)
        && let Ok(said) = serde_json::from_value(value)
    {
        trigger = said;
        many = true;
    }
    let mut follows = Vec::new();
    for follow in super::r5516_reflexive::r5516_follow_texts(&trigger.0, &trigger.1, written) {
        if many {
            follows.extend(cp5_that_many(&follow));
        } else {
            follows.push(follow);
        }
    }
    let mut out = Vec::new();
    for text in written(&head).into_iter().take(CP5_HEADS) {
        let Some(first) = text.strip_suffix('.') else {
            continue;
        };
        for (first, links) in cp5_any_number(first) {
            for link in &links {
                for follow in &follows {
                    out.push(format!("{first}. {link}{follow}"));
                }
            }
        }
        if out.len() >= CP5_MOST {
            break;
        }
    }
    out
}

/// The name the last step before binds, also inside its optional step.
fn cp5_bound_name(before: &[Effect]) -> Option<String> {
    let last = serde_json::to_value(before.last()?).ok()?;
    let (verb, body) = last.as_object()?.iter().next()?;
    let body = if verb == "May" {
        body.get("effects")?
            .as_array()?
            .last()?
            .as_object()?
            .values()
            .next()?
    } else {
        body
    };
    body.get("as")?.as_str().map(str::to_owned)
}

/// Every amount in the value that counts what `name` bound, as X; whether one was.
fn cp5_x(value: &mut Value, name: &str) -> bool {
    let counted = json!({ "CountOf": { "of": { "Bound": name }, "filter": [] } });
    if *value == counted {
        *value = json!("X");
        return true;
    }
    let mut changed = false;
    match value {
        Value::Object(map) => {
            for inner in map.values_mut() {
                changed |= cp5_x(inner, name);
            }
        }
        Value::Array(items) => {
            for item in items {
                changed |= cp5_x(item, name);
            }
        }
        _ => {}
    }
    changed
}

/// The trigger's words with X said as "that many": "up to that many target creatures each get -2/-2", "draw that many
/// cards", "deals that much damage".
fn cp5_that_many(rest: &str) -> Vec<String> {
    if rest.contains(", where X is") {
        return Vec::new();
    }
    let said = rest
        .swap_all("up to X target ", "up to that many target ")
        .swap_all(" X target ", " that many target ")
        .swap_all("draw X cards", "draw that many cards")
        .swap_all(" X damage", " that much damage");
    if said.contains(" X ") || said.contains("X/") {
        return Vec::new();
    }
    let mut out = vec![said.clone()];
    // Each of several targets gets the change: "up to that many target creatures each get -2/-2".
    for verb in ["get", "gain"] {
        let plain = format!("target creatures {verb} ");
        if said.contains(&plain) {
            out.push(said.swap_all(&plain, &format!("target creatures each {verb} ")));
        }
    }
    out
}

/// The step's words with the links that may follow them: "When you do, ", and after a step that may take none
/// ("sacrifice any number of artifacts") also "When you sacrifice one or more artifacts this way, "; such a step is
/// also an optional step of one or more ("you may discard any number of cards", "you may sacrifice one or more
/// Treasures").
fn cp5_any_number(first: &str) -> Vec<(String, Vec<String>)> {
    let done = "When you do, ".to_owned();
    let mut out = vec![(first.to_owned(), vec![done.clone()])];
    let Some((head, rest)) = first.rsplit_once(", ") else {
        return out;
    };
    let rest = rest.strip_prefix("you ").unwrap_or(rest);
    let Some((verb, tail)) = rest.cut_once(" any number of ") else {
        return out;
    };
    if verb.contains(' ') {
        return out;
    }
    out[0]
        .1
        .push(format!("When you {verb} one or more {tail} this way, "));
    for many in ["any number of", "one or more"] {
        out.push((
            format!("{head}, you may {verb} {many} {tail}"),
            vec![done.clone()],
        ));
    }
    out
}

/// Whether the ability is activated with a restriction, said after all its steps ("Activate only as a sorcery."):
/// "When you do" goes before it, which the steps before do not show.
fn cp5_restricted(ability: &Ability) -> bool {
    let Some(value) = value_of(ability) else {
        return true;
    };
    ["Activated", "Loyalty"].iter().any(|head| {
        value
            .get(*head)
            .and_then(Value::as_object)
            .is_some_and(|body| {
                body.keys()
                    .any(|key| !matches!(key.as_str(), "cost" | "targets" | "effects"))
            })
    })
}
