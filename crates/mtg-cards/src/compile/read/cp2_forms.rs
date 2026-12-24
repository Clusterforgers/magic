//! cp2 conditions inside effects, written as printed whatever the steps they govern. The printed text follows two
//! rules for the whole group, each written once: the translators' shapes of a condition or of conditional steps say
//! what the compiler's say (this file: a count of a group is "you control ...", the cards a step named wherever they
//! went, "if you do" after any step you take that takes one thing, a reflexive trigger after it, two steps on one test
//! or on opposite tests as one step or a step and its replacement); and a condition on what a step before did is said
//! with that step's player and verb (`cp2_context`).

use crate::compile::read::ability_json::{ability_of, value_of};
use std::cell::Cell;

use serde_json::{Value, json};

use crate::ability::Ability;
use crate::compile::read::distinct::Distinct as _;
use crate::effect::Effect;
use crate::value::Condition;

thread_local! {
    /// Whether this writer is writing an ability now: the shapes it writes are not written in shapes again.
    static CP2_WRITING: Cell<bool> = const { Cell::new(false) };
}

/// Ends this writer's turn, also when a writer panics.
struct Cp2Done;

impl Drop for Cp2Done {
    fn drop(&mut self) {
        CP2_WRITING.set(false);
    }
}

/// The zones a translator lists to count the cards a step named wherever they went.
const CP2_ZONES: [&str; 6] = [
    "Battlefield",
    "Hand",
    "Library",
    "Graveyard",
    "Exile",
    "Stack",
];

/// The steps whose binding counts what they took: the zone moves, the draw and the destruction.
const CP2_STEPS: [&str; 9] = [
    "Sacrifice",
    "Discard",
    "Exile",
    "Mill",
    "Move",
    "Destroy",
    "Draw",
    "ExileTop",
    "SacrificeUpTo",
];

/// Adds the wordings of an ability with a conditional step no other writer words: the ability in the compiler's
/// shapes, else its conditions said in context.
pub(super) fn cp2_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    if CP2_WRITING.get()
        || !texts.is_empty()
        || !ability
            .effects()
            .iter()
            .any(|effect| matches!(effect, Effect::If { .. }))
    {
        return;
    }
    CP2_WRITING.set(true);
    let _done = Cp2Done;
    let normals = cp2_normals(ability);
    for normal in &normals {
        cp2_extend(texts, written(normal));
    }
    if !texts.is_empty() {
        return;
    }
    super::cp2_context::cp2_context_wordings(ability, written, texts);
    for normal in &normals {
        super::cp2_context::cp2_context_wordings(normal, written, texts);
    }
}

/// Keeps the first wordings of a rewritten ability: its two conditional steps have one for each pair of theirs, and every
/// writer after looks through the list for each wording it adds.
pub(super) fn cp2_keep_few(texts: &mut Vec<String>) {
    const MOST: usize = 4096;
    if CP2_WRITING.get() {
        texts.truncate(MOST);
    }
}

/// Adds the wordings not in the list yet.
pub(super) fn cp2_extend(texts: &mut Vec<String>, more: Vec<String>) {
    // "Then" opens a sentence once.
    texts.add_new(more.into_iter().filter(|text| !text.contains("hen then ")));
}

/// The ability in the compiler's shapes, each conditional step in the shapes the print says it in: two steps on
/// opposite conditions as a step and the one that replaces it ("... instead"), and as one step with an "otherwise";
/// none when it has those shapes already.
pub(super) fn cp2_normals(ability: &Ability) -> Vec<Ability> {
    let Some(original) = value_of(ability) else {
        return Vec::new();
    };
    let Some(head) = original
        .as_object()
        .and_then(|map| map.keys().next().cloned())
    else {
        return Vec::new();
    };
    let targets = original[&head].get("targets").cloned().unwrap_or(json!([]));
    let Some(effects) = original[&head]
        .get("effects")
        .and_then(Value::as_array)
        .cloned()
    else {
        return Vec::new();
    };
    let mut base = effects;
    for effect in &mut base {
        if let Some(condition) = effect
            .get_mut("If")
            .and_then(|body| body.get_mut("condition"))
        {
            cp2_counted(condition);
        }
    }
    cp2_performed(&mut base, &targets);
    let mut shapes = vec![cp2_joined(&base, false), cp2_joined(&base, true)];
    shapes.push(cp2_split(&cp2_joined(&base, false)));
    shapes.push(cp2_amounts(&cp2_joined(&base, true)));
    let mut out: Vec<Ability> = Vec::new();
    for shape in shapes {
        let mut value = original.clone();
        value[&head]["effects"] = Value::Array(shape);
        if value == original {
            continue;
        }
        if let Ok(normal) = ability_of(&value)
            && !out.contains(&normal)
        {
            out.push(normal);
        }
    }
    out
}

/// The conditions with a translator's count written as the compiler's: a count of the objects of a group as the count
/// of that group (`CountOf` of `Each`), and the cards a step named found in every zone as the count of what the step
/// named (`Count` of `Is` a binding). Whether one changed.
fn cp2_counted(condition: &mut Value) -> bool {
    let mut changed = false;
    match condition {
        Value::Array(items) => {
            for item in items {
                changed |= cp2_counted(item);
            }
        }
        Value::Object(fields) => {
            for field in fields.values_mut() {
                changed |= cp2_counted(field);
            }
        }
        _ => {}
    }
    if let Some(replaced) = cp2_group_count(condition).or_else(|| cp2_named_count(condition)) {
        *condition = replaced;
        return true;
    }
    changed
}

/// `CountOf` of the objects of a group, with no more qualities or more: the count of the group with them.
fn cp2_group_count(condition: &Value) -> Option<Value> {
    let count = condition.get("CountOf")?;
    let group = count.get("subject")?.get("Each")?.as_array()?;
    let mut selector = group.clone();
    selector.extend(count.get("selector")?.as_array()?.iter().cloned());
    Some(json!({ "Compare": {
        "left": { "Count": selector },
        "op": count.get("op")?,
        "right": count.get("right")?,
    } }))
}

/// A count of the objects that are what a step named, in any zone: the count of what the step named.
fn cp2_named_count(condition: &Value) -> Option<Value> {
    let compare = condition.get("Compare")?;
    let preds = compare.get("left")?.get("Count")?.as_array()?;
    let name = preds.iter().find_map(|pred| pred.get("Is")?.get("Bound"))?;
    let anywhere = |pred: &Value| {
        pred.get("AnyOf")
            .and_then(Value::as_array)
            .is_some_and(|zones| {
                zones.len() == CP2_ZONES.len()
                    && CP2_ZONES
                        .iter()
                        .all(|zone| zones.contains(&json!({ "In": zone })))
            })
    };
    preds.iter().any(anywhere).then_some(())?;
    let rest: Vec<Value> = preds
        .iter()
        .filter(|pred| !anywhere(pred) && pred.get("Is").is_none())
        .cloned()
        .collect();
    Some(json!({ "CountOf": {
        "subject": { "Bound": name },
        "selector": rest,
        "op": compare.get("op")?,
        "right": compare.get("right")?,
    } }))
}

/// The step that bound `name`, with the player who took it: the step right before, or the last step of the "may", the
/// conditional step or the payment right before.
pub(super) fn cp2_binder<'a>(
    before: &'a [Value],
    name: &str,
) -> Option<(&'a str, &'a Value, Value)> {
    let last = before.last()?;
    let (verb, body) = last.as_object()?.iter().next()?;
    let binds = |body: &Value| {
        body.get("as").and_then(Value::as_str) == Some(name)
            || body
                .get("excess")
                .and_then(|excess| excess.get("as"))
                .and_then(Value::as_str)
                == Some(name)
    };
    let who = |body: &Value| body.get("who").cloned().unwrap_or(json!("You"));
    if binds(body) {
        return Some((verb.as_str(), body, who(body)));
    }
    let inner = match verb.as_str() {
        "May" => body.get("effects"),
        "If" => body.get("then"),
        "Pay" => body.get("unpaid").or_else(|| body.get("paid")),
        _ => None,
    }?;
    let step = inner.as_array()?.last()?;
    let (inner_verb, inner_body) = step.as_object()?.iter().next()?;
    binds(inner_body).then_some(())?;
    // The player of a "may" decides; the step says who takes it otherwise.
    let player = if verb == "May" && body.get("who").is_some() {
        who(body)
    } else {
        who(inner_body)
    };
    Some((inner_verb.as_str(), inner_body, player))
}

/// Whether the step takes at most one thing: its default count, or one object it names.
fn cp2_single(body: &Value, targets: &Value) -> bool {
    if body.get("count").is_some_and(|count| count != &json!(1)) {
        return false;
    }
    match body.get("what") {
        None => true,
        Some(what) if what == &json!("This") || what.get("Bound").is_some() => true,
        Some(what) => what
            .get("Target")
            .and_then(Value::as_u64)
            .and_then(|index| targets.get(usize::try_from(index).ok()?))
            .is_some_and(|spec| {
                spec.get("bounds")
                    .is_none_or(|bounds| bounds.get("max") == Some(&json!(1)))
            }),
    }
}

/// Whether a condition asks if the step before took what it binds (`Some(true)`) or took nothing (`Some(false)`), with
/// that step's player; `None` for any other condition.
pub(super) fn cp2_did(
    condition: &Value,
    before: &[Value],
    targets: &Value,
) -> Option<(bool, Value)> {
    let (name, selector, op, right) = if let Some(count) = condition.get("CountOf") {
        let name = count.get("subject")?.get("Bound")?.as_str()?;
        (
            name.to_owned(),
            count.get("selector")?.clone(),
            count.get("op")?,
            count.get("right")?,
        )
    } else {
        let compare = condition.get("Compare")?;
        let name = compare.get("left")?.get("Bound")?.as_str()?;
        let name = name.strip_suffix("~moved").unwrap_or(name);
        (
            name.to_owned(),
            json!([]),
            compare.get("op")?,
            compare.get("right")?,
        )
    };
    let (verb, body, player) = cp2_binder(before, &name)?;
    // After a payment or a conditional step, "you do" would ask about the payment or the condition.
    let container = before.last()?.as_object()?.keys().next()?;
    if matches!(container.as_str(), "Pay" | "If") {
        return None;
    }
    CP2_STEPS.contains(&verb).then_some(())?;
    let same_kind = selector == json!([]) || Some(&selector) == body.get("filter");
    same_kind.then_some(())?;
    let single = cp2_single(body, targets);
    let did = match (op.as_str()?, right.as_i64()?) {
        ("Ge" | "Eq", 1) | ("Gt", 0) if single => true,
        ("Eq" | "Ge", count) if body.get("count") == Some(&json!(count)) && count > 1 => true,
        // None of more than one is not "can't": the step may have taken fewer.
        ("Eq" | "Le", 0) | ("Lt", 1) if single => false,
        _ => return None,
    };
    Some((did, player))
}

/// "If you do" after any step you take that takes one thing and "If you don't" after an optional one, as `Performed`
/// and its negation, and a reflexive trigger after it as the trigger alone ("When you do", CR 603.12). Whether one
/// changed.
fn cp2_performed(effects: &mut [Value], targets: &Value) -> bool {
    let mut changed = false;
    for at in 1..effects.len() {
        let (before, after) = effects.split_at_mut(at);
        let Some(body) = after[0].get("If") else {
            continue;
        };
        let Some(condition) = body.get("condition") else {
            continue;
        };
        let Some((did, player)) = cp2_did(condition, before, targets) else {
            continue;
        };
        // After a step you must take, "If you don't" reads as a refusal: "If you can't" is said in context.
        let optional =
            before.last().is_some_and(|last| last.get("May").is_some()) || cp2_chosen_up_to(before);
        if player != json!("You") || (!did && !optional) {
            continue;
        }
        let then = body
            .get("then")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let otherwise = body
            .get("otherwise")
            .and_then(Value::as_array)
            .is_some_and(|list| !list.is_empty());
        if did
            && !otherwise
            && let [reflexive] = then.as_slice()
            && reflexive.get("Reflexive").is_some()
        {
            after[0] = reflexive.clone();
        } else {
            after[0]["If"]["condition"] = if did {
                json!("Performed")
            } else {
                json!({ "Not": "Performed" })
            };
        }
        changed = true;
    }
    changed
}

/// Two conditional steps in a row on one test said as one: on the same condition, its steps together; on opposite
/// conditions, the step that holds when nothing happened first and the other as the one that replaces it, or
/// (`otherwise`) one step with the other as its `otherwise`. Only when the steps of each leave the other's condition
/// as it was.
fn cp2_joined(effects: &[Value], otherwise: bool) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for effect in effects {
        let pair = (out.last().and_then(cp2_branch), cp2_branch(effect));
        let (Some((first, first_then)), Some((second, second_then))) = pair else {
            out.push(effect.clone());
            continue;
        };
        let kept = cp2_keeps(&second, &first_then) && cp2_keeps(&first, &second_then);
        let replaced = if first == second && cp2_keeps(&second, &first_then) {
            let mut then = first_then;
            then.extend(second_then);
            vec![json!({ "If": { "condition": first, "then": then } })]
        } else if kept && cp2_opposite(&first, &second) {
            let ((held, then), other) = if cp2_negative(&first) && !cp2_negative(&second) {
                ((second, second_then), first_then)
            } else {
                ((first, first_then), second_then)
            };
            if otherwise {
                vec![json!({ "If": { "condition": held, "then": then, "otherwise": other } })]
            } else {
                vec![
                    json!({ "If": { "condition": cp2_not(&held), "then": other } }),
                    json!({ "If": { "condition": held, "then": then } }),
                ]
            }
        } else {
            out.push(effect.clone());
            continue;
        };
        out.pop();
        out.extend(replaced);
    }
    out
}

/// Each step with an `otherwise` as the step done when its condition does not hold, then the step that replaces it
/// ("... instead"), when that step leaves the condition as it was.
fn cp2_split(effects: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for effect in effects {
        let parts = effect.get("If").and_then(|body| {
            Some((
                body.get("condition")?,
                body.get("then")?.as_array()?,
                body.get("otherwise")?.as_array()?,
            ))
        });
        match parts {
            Some((condition, then, other)) if !other.is_empty() && cp2_keeps(condition, other) => {
                out.push(json!({ "If": { "condition": cp2_not(condition), "then": other } }));
                out.push(json!({ "If": { "condition": condition, "then": then } }));
            }
            _ => out.push(effect.clone()),
        }
    }
    out
}

/// Whether the steps leave the condition as it was.
fn cp2_keeps(condition: &Value, steps: &[Value]) -> bool {
    let typed = (
        serde_json::from_value::<Condition>(condition.clone()),
        serde_json::from_value::<Vec<Effect>>(Value::Array(steps.to_vec())),
    );
    matches!(typed, (Ok(condition), Ok(steps)) if super::gn1jb_steps::gn1jb_keeps(&condition, &steps))
}

/// The condition that holds exactly when this one does not.
fn cp2_not(condition: &Value) -> Value {
    condition
        .get("Not")
        .cloned()
        .unwrap_or_else(|| json!({ "Not": condition }))
}

/// The condition and steps of a conditional step with no `otherwise`.
fn cp2_branch(effect: &Value) -> Option<(Value, Vec<Value>)> {
    let body = effect.get("If")?;
    if body
        .get("otherwise")
        .and_then(Value::as_array)
        .is_some_and(|list| !list.is_empty())
    {
        return None;
    }
    Some((
        body.get("condition")?.clone(),
        body.get("then")?.as_array()?.clone(),
    ))
}

/// Whether a condition asks that something did not happen or is zero: a "not", a comparison with none.
fn cp2_negative(condition: &Value) -> bool {
    if condition.get("Not").is_some() {
        return true;
    }
    let compare = condition
        .get("Compare")
        .or_else(|| condition.get("CountOf"));
    compare.is_some_and(|compare| {
        matches!(
            (
                compare.get("op").and_then(Value::as_str),
                compare.get("right").and_then(Value::as_i64)
            ),
            (Some("Eq" | "Le"), Some(0)) | (Some("Lt"), Some(1))
        )
    })
}

/// The comparison and number that hold when a count compared this way does not (a count is never below zero).
fn cp2_count_negated(op: &str, right: i64) -> Vec<(&'static str, i64)> {
    match (op, right) {
        ("Eq" | "Le", 0) | ("Lt", 1) => vec![("Ge", 1), ("Gt", 0), ("Ne", 0)],
        ("Ge", 1) | ("Gt" | "Ne", 0) => vec![("Eq", 0), ("Lt", 1), ("Le", 0)],
        ("Ge", n) => vec![("Lt", n), ("Le", n - 1)],
        ("Lt", n) => vec![("Ge", n), ("Gt", n - 1)],
        ("Gt", n) => vec![("Le", n), ("Lt", n + 1)],
        ("Le", n) => vec![("Gt", n), ("Ge", n + 1)],
        _ => Vec::new(),
    }
}

/// Whether exactly one of two conditions holds: the opposites `gn1jb` knows, a count against a number on the other
/// side of it, a kicker paid or none, and one object with a quality compared the other way.
pub(super) fn cp2_opposite(first: &Value, second: &Value) -> bool {
    let typed = (
        serde_json::from_value::<Condition>(first.clone()),
        serde_json::from_value::<Condition>(second.clone()),
    );
    if let (Ok(one), Ok(other)) = typed
        && super::gn1jb_steps::gn1jb_opposite(&one, &other)
    {
        return true;
    }
    let kicked = |one: &Value, other: &Value| {
        one == &json!("Kicked")
            && (other == &json!({ "Compare": { "left": "Kicks", "op": "Eq", "right": 0 } })
                || other == &json!({ "Not": "Kicked" }))
    };
    if kicked(first, second) || kicked(second, first) {
        return true;
    }
    for key in ["Compare", "CountOf"] {
        let (Some(one), Some(other)) = (first.get(key), second.get(key)) else {
            continue;
        };
        let rest = |value: &Value| {
            let mut value = value.clone();
            if let Some(fields) = value.as_object_mut() {
                fields.remove("op");
                fields.remove("right");
            }
            value
        };
        let numbers = (
            one.get("op").and_then(Value::as_str),
            one.get("right").and_then(Value::as_i64),
            other.get("op").and_then(Value::as_str),
            other.get("right").and_then(Value::as_i64),
        );
        if let (Some(op), Some(right), Some(other_op), Some(other_right)) = numbers
            && rest(one) == rest(other)
            && cp2_count_negated(op, right).contains(&(other_op, other_right))
        {
            return true;
        }
        if key == "CountOf"
            && one.get("op") == other.get("op")
            && one.get("right") == other.get("right")
        {
            return cp2_quality_negated(one, other);
        }
    }
    false
}

/// Whether two counts of one object differ only in one quality compared the other way ("less than or equal to" and
/// "greater than"), each held by the one object.
fn cp2_quality_negated(one: &Value, other: &Value) -> bool {
    let held = matches!(
        (
            one.get("op").and_then(Value::as_str),
            one.get("right").and_then(Value::as_i64)
        ),
        (Some("Ge" | "Eq"), Some(1))
    );
    let (Some(first), Some(second)) = (
        one.get("selector").and_then(Value::as_array),
        other.get("selector").and_then(Value::as_array),
    ) else {
        return false;
    };
    if !held || one.get("subject") != other.get("subject") || first.len() != second.len() {
        return false;
    }
    let differ: Vec<(&Value, &Value)> = first.iter().zip(second).filter(|(a, b)| a != b).collect();
    let [(a, b)] = differ.as_slice() else {
        return false;
    };
    let (Some(a), Some(b)) = (a.get("Compare"), b.get("Compare")) else {
        return false;
    };
    let flipped = |op: &str| match op {
        "Lt" => "Ge",
        "Ge" => "Lt",
        "Le" => "Gt",
        "Gt" => "Le",
        "Eq" => "Ne",
        _ => "Eq",
    };
    a.get("stat") == b.get("stat")
        && a.get("to") == b.get("to")
        && a.get("op")
            .and_then(Value::as_str)
            .is_some_and(|op| b.get("op") == Some(&json!(flipped(op))))
}

/// Each step with an `otherwise` whose two steps differ in one amount as the one step with the amount that holds when
/// the condition does ("deals 2 damage ... deals 4 damage instead"): the amount is judged as the step runs either way.
fn cp2_amounts(effects: &[Value]) -> Vec<Value> {
    effects
        .iter()
        .map(|effect| cp2_amount(effect).unwrap_or_else(|| effect.clone()))
        .collect()
}

/// The step of [`cp2_amounts`], or `None` when the steps differ in more than one amount.
fn cp2_amount(effect: &Value) -> Option<Value> {
    let body = effect.get("If")?;
    let ([then], [otherwise]) = (
        body.get("then")?.as_array()?.as_slice(),
        body.get("otherwise")?.as_array()?.as_slice(),
    ) else {
        return None;
    };
    let mut step = then.clone();
    let mut differences = 0;
    cp2_join_amounts(
        &mut step,
        otherwise,
        body.get("condition")?,
        &mut differences,
    )?;
    (differences == 1).then_some(())?;
    serde_json::from_value::<Effect>(step.clone()).ok()?;
    Some(step)
}

/// Writes into `then` the conditional amount at each place it differs from `otherwise`, counting the places; `None`
/// when they differ in shape.
fn cp2_join_amounts(
    then: &mut Value,
    otherwise: &Value,
    condition: &Value,
    differences: &mut usize,
) -> Option<()> {
    if then == otherwise {
        return Some(());
    }
    match (then.as_object_mut(), otherwise.as_object()) {
        (Some(fields), Some(other)) if fields.len() == other.len() => {
            for (key, inner) in fields.iter_mut() {
                cp2_join_amounts(inner, other.get(key)?, condition, differences)?;
            }
            Some(())
        }
        _ => {
            *differences += 1;
            *then = json!({ "When": { "condition": condition, "then": then.clone(), "otherwise": otherwise } });
            Some(())
        }
    }
}

/// Whether the last step takes what a choice of up to some number right before it named: "you may put a creature card
/// ... onto the battlefield" chooses none or one, and "If you don't" asks about that choice.
fn cp2_chosen_up_to(before: &[Value]) -> bool {
    let [.., choice, step] = before else {
        return false;
    };
    let Some(choose) = choice.get("Choose") else {
        return false;
    };
    let none_allowed = choose
        .get("count")
        .and_then(|count| count.get("min"))
        .is_some_and(|min| min == &json!(0));
    let named = choose.get("as").zip(
        step.as_object()
            .and_then(|map| map.values().next())
            .and_then(|body| body.get("what"))
            .and_then(|what| what.get("Bound")),
    );
    none_allowed && named.is_some_and(|(name, what)| name == what)
}
