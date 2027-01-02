//! clbeside: several groups put into one place together ("reveal those cards, put them into your hand"). The rules move
//! them by one effect, and what watches sees them at once; the writers know a list of moves, one for each group, so the
//! one move is written as that list. Rules that hold the list itself put the groups there one after another, which no text
//! says, and have no wording.

use std::cell::Cell;

use serde_json::{Value, json};

use crate::ability::Ability;
use crate::compile::read::ability_json::{ability_of, value_of};

thread_local! {
    /// Whether the moves are listed already: what the walk along a clause asks the writers then is a part of the list.
    static LISTED: Cell<bool> = const { Cell::new(false) };
}

/// Ends the time the moves are listed, also when a writer panics.
struct Unlisted;

impl Drop for Unlisted {
    fn drop(&mut self) {
        LISTED.set(false);
    }
}

/// What `ask` says of an ability whose moves are listed.
pub(super) fn listing<T>(ask: impl FnOnce() -> T) -> T {
    LISTED.set(true);
    let _unlisted = Unlisted;
    ask()
}

/// How an ability moves several groups into one place.
#[derive(Debug)]
pub(super) enum Moves {
    /// It does not.
    None,
    /// One right after the other.
    Apart,
    /// By one effect: the ability with a move for each group, as the writers know it.
    AtOnce(Box<Ability>),
}

/// How `ability` moves several groups into one place.
pub(super) fn moves(ability: &Ability) -> Moves {
    if LISTED.get() {
        return Moves::None;
    }
    let Some(shared) = value_of(ability) else {
        return Moves::None;
    };
    let json = shared.to_string();
    if !json.contains("\"Move\"") || !json.contains("\"Bound\"") {
        return Moves::None;
    }
    let mut value: Value = (*shared).clone();
    if apart(&value) {
        return Moves::Apart;
    }
    if !json.contains("\"Union\"") || !listed(&mut value) {
        return Moves::None;
    }
    ability_of(&value).map_or(Moves::None, |listed| Moves::AtOnce(Box::new(listed)))
}

/// What an effect that does nothing but move moves, and where it puts it.
fn moved(effect: &Value) -> Option<(&Value, &Value)> {
    let fields = effect.get("Move")?.as_object()?;
    (fields.len() == 2).then_some((fields.get("what")?, fields.get("to")?))
}

/// Where an effect puts one bound group.
fn bound_to(effect: &Value) -> Option<&Value> {
    let (what, to) = moved(effect)?;
    what.get("Bound").map(|_| to)
}

/// Whether some list of effects puts one bound group right after another into the same place.
fn apart(value: &Value) -> bool {
    match value {
        Value::Array(items) => {
            items
                .windows(2)
                .any(|two| bound_to(&two[0]).is_some_and(|to| bound_to(&two[1]) == Some(to)))
                || items.iter().any(apart)
        }
        Value::Object(fields) => fields.values().any(apart),
        _ => false,
    }
}

/// The moves, one for each group, of an effect that moves several bound groups.
fn each_group(effect: &Value) -> Option<Vec<Value>> {
    let (what, to) = moved(effect)?;
    let groups = what.get("Union")?.as_array()?;
    (groups.iter().all(|group| group.get("Bound").is_some())).then(|| {
        let one = |group: &Value| json!({ "Move": { "what": group, "to": to } });
        groups.iter().map(one).collect()
    })
}

/// Writes every move of several bound groups as one for each; whether there was any.
fn listed(value: &mut Value) -> bool {
    match value {
        Value::Array(items) => {
            let mut any = false;
            let mut all = Vec::with_capacity(items.len());
            for mut item in std::mem::take(items) {
                if let Some(moves) = each_group(&item) {
                    any = true;
                    all.extend(moves);
                } else {
                    any |= listed(&mut item);
                    all.push(item);
                }
            }
            *items = all;
            any
        }
        Value::Object(fields) => {
            let mut any = false;
            for field in fields.values_mut() {
                any |= listed(field);
            }
            any
        }
        _ => false,
    }
}
