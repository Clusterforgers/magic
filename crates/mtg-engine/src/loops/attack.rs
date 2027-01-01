//! An attack a loop repeats: each round of a loop of combats may bring another creature, so the same declaration names one
//! more. Where a player attacks with every creature of a name, the declaration is known by that and not by the creatures
//! ("every Godo attacks Ann"), and the next round is declared with those there are by then.

use std::collections::BTreeMap;

use mtg_core::ids::ObjectId;
use serde_json::Value;

use crate::combat::AttackTarget;
use crate::decision::{Answer, Decision, DecisionKind};
use crate::state::GameState;

/// The field that holds such an attack in the answers of a cycle.
const EVERY: &str = "@every";

/// Whom every creature of a name attacks, by the name.
type Every = BTreeMap<String, AttackTarget>;

fn name(state: &GameState, id: ObjectId) -> Option<&str> {
    Some(&state.object(id)?.card().name)
}

/// What `answer` declares of `decision`, when every creature of each name it attacks with attacks one player or
/// permanent and nothing beside.
pub(crate) fn every(state: &GameState, decision: &Decision, answer: &Answer) -> Option<Value> {
    let (DecisionKind::DeclareAttackers(options), Answer::DeclareAttackers(attackers)) =
        (&decision.kind, answer)
    else {
        return None;
    };
    let mut every = Every::new();
    for (id, target) in attackers {
        let kept = every.entry(name(state, *id)?.to_owned()).or_insert(*target);
        if kept != target {
            return None;
        }
    }
    let named = |id| name(state, id).is_some_and(|name| every.contains_key(name));
    let could = options
        .attackers
        .iter()
        .filter(|option| named(option.object));
    if every.is_empty() || could.count() != attackers.len() {
        return None;
    }
    let every = serde_json::to_value(every).ok()?;
    Some(Value::Object(
        [(EVERY.to_owned(), every)].into_iter().collect(),
    ))
}

/// The attack [`every`] wrote as `value`, with the creatures `decision` offers now; `None` for any other value.
pub(crate) fn again(state: &GameState, decision: &Decision, value: &Value) -> Option<Answer> {
    let DecisionKind::DeclareAttackers(options) = &decision.kind else {
        return None;
    };
    let every: Every = serde_json::from_value(value.get(EVERY)?.clone()).ok()?;
    let attackers = options.attackers.iter().filter_map(|option| {
        let target = every.get(name(state, option.object)?)?;
        Some((option.object, *target))
    });
    Some(Answer::DeclareAttackers(attackers.collect()))
}
