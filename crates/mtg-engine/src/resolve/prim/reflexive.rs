//! `Effect::Reflexive`: a reflexive triggered ability ("when you do", CR 603.12) triggers and waits for the stack.

use std::collections::BTreeSet;

use mtg_cards::effect::Effect;
use mtg_cards::refs::{Ref, TargetSpec};
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::Amount;
use serde_json::{Value, json};

use super::delayed_trigger::{Origin, origin};
use super::may::was_done;
use super::wrong_effect;
use crate::abilities::Cause;
use crate::choose::Target;
use crate::events::Event;
use crate::resolve::{Cx, ResolveError, Run, Scope};
use crate::snapshot::Snapshot;
use crate::triggers::{DelayedCreated, DelayedId, Triggered};

/// When the step before it was carried out (a step that reports nothing counts as done), the trigger is set up and
/// triggers at once; it goes on the stack, with its targets chosen then, the next time a player would receive priority,
/// and is removed when a target it needs has no legal choice (CR 603.3d). After a step that puts counters it triggers
/// once for each such number of counters really put (`ce6_each_counter`). It sees the names this resolution bound. With
/// an intervening "if" it triggers only while the condition holds, and does nothing if it no longer holds as it resolves.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::Reflexive {
        targets,
        effects,
        condition,
    } = effect
    else {
        return Err(wrong_effect("Reflexive"));
    };
    let times = if before_was_done(cx) {
        super::ce6_each_counter::times(cx)?
    } else {
        0
    };
    if times == 0 {
        return Ok(Run::events(Vec::new()));
    }
    // An intervening "if" is read now, and again as the trigger resolves (CR 603.4).
    if let Some(condition) = condition
        && !cx.scope.holds(condition)?
    {
        return Ok(Run::events(Vec::new()));
    }
    let effects = match condition {
        Some(condition) => vec![Effect::If {
            condition: condition.clone(),
            then: effects.clone(),
            otherwise: Vec::new(),
        }],
        None => effects.clone(),
    };
    let Origin {
        source,
        snapshot,
        ability,
        from,
        mut bindings,
    } = origin(cx)?;
    // Targets of its own are the ones its effects name, not those of this resolution.
    if !targets.is_empty() {
        bindings.retain(|(name, _)| !name.starts_with(crate::resolve::W7D_LEGAL));
    }
    let first = cx.state().next_delayed;
    let created = DelayedCreated {
        id: DelayedId(first),
        source,
        snapshot: snapshot.clone(),
        controller: cx.controller(),
        ability,
        // It triggers below, not on an event: this pattern never matches.
        when: TriggerPattern::AnyOf(Vec::new()),
        once: true,
        this_turn: true,
        later_turn: false,
        until: None,
        effects,
        targets: fixed_targets(cx, targets),
        bindings,
        intervening_if: None,
        kept: None,
        origin: from,
        shield: None,
    };
    let triggered = Triggered {
        source,
        ability,
        origin: from,
        controller: cx.controller(),
        // What the earlier steps took away (a sacrificed creature) stays readable as it was (CR 608.2h).
        cause: Cause {
            snapshots: known_by_now(cx),
            amount: amount_before(cx),
            r111_paid: cx
                .resolving
                .bindings()
                .get(crate::resolve::R5520_PAID)
                .cloned()
                .unwrap_or_default(),
            bound: named_by_targets(cx, &created.targets),
            ..Cause::default()
        },
        snapshot,
        delayed: None,
    };
    let events = (first..first.saturating_add(u64::from(times)))
        .map(DelayedId)
        .flat_map(|id| {
            [
                Event::DelayedTriggerCreated(Box::new(DelayedCreated {
                    id,
                    ..created.clone()
                })),
                Event::AbilityTriggered(Box::new(Triggered {
                    delayed: Some(id),
                    ..triggered.clone()
                })),
            ]
        })
        .collect();
    Ok(Run::events(events))
}

/// What the earlier steps took away, then what the event that triggered this resolution is known by: "that spell's mana
/// value" of a spell countered before the reflexive trigger resolves is the one it had (CR 608.2h).
fn known_by_now(cx: &Cx<'_>) -> Vec<Snapshot> {
    let mut known = cx.resolving.snapshots().to_vec();
    for shot in cx.scope.snapshots.iter().copied() {
        if !known.iter().any(|one| one.reference() == shot.reference()) {
            known.push(shot.clone());
        }
    }
    known
}

/// The targets with the names this resolution bound written in ("target creature with power less than or equal to that
/// creature's power"): they are announced later, when nothing reads those names.
fn fixed_targets(cx: &Cx<'_>, targets: &[TargetSpec]) -> Vec<TargetSpec> {
    let fixed = serde_json::to_value(targets).ok().and_then(|mut value| {
        fix_bound(&cx.scope, &mut value)?;
        serde_json::from_value(value).ok()
    });
    fixed.unwrap_or_else(|| targets.to_vec())
}

/// The names this resolution bound that the targets still name ("target creature card exiled this way").
fn named_by_targets(cx: &Cx<'_>, targets: &[TargetSpec]) -> Vec<(String, Vec<Target>)> {
    fn names(value: &Value, found: &mut BTreeSet<String>) {
        match value {
            Value::Array(items) => items.iter().for_each(|item| names(item, found)),
            Value::Object(fields) => {
                for (key, inner) in fields {
                    match inner {
                        Value::String(name) if key == "Bound" => {
                            found.insert(name.clone());
                        }
                        _ => names(inner, found),
                    }
                }
            }
            _ => {}
        }
    }
    let mut found = BTreeSet::new();
    if let Ok(value) = serde_json::to_value(targets) {
        names(&value, &mut found);
    }
    found
        .into_iter()
        .filter_map(|name| {
            let named = cx.scope.bindings.get(&name)?.clone();
            Some((name, named))
        })
        .collect()
}

/// Writes in each comparison, controller, owner, number of targets and divided amount that reads a bound name; `None` when one
/// can't be read.
fn fix_bound(scope: &Scope<'_>, value: &mut Value) -> Option<()> {
    match value {
        Value::Array(items) => {
            return items.iter_mut().try_for_each(|item| fix_bound(scope, item));
        }
        Value::Object(fields) => {
            for whose in ["ControlledBy", "OwnedBy"] {
                let Some(who) = fields.get(whose) else {
                    continue;
                };
                // "That player" of the event this resolution reads is nobody to the trigger, which has no event of its own.
                let of_event = who == "Triggering";
                if !of_event && !names_bound(who) {
                    continue;
                }
                let who: Ref = serde_json::from_value(who.clone()).ok()?;
                match *scope.players(&who).unwrap_or_default() {
                    [player] => {
                        let seat = super::continuous::r110_seat_of(player)?;
                        fields.insert(whose.to_owned(), json!({ "R110Seat": seat }));
                    }
                    _ if of_event || whose == "OwnedBy" => {}
                    _ => return None,
                }
            }
            if let Some(to) = fields
                .get_mut("Compare")
                .and_then(|compared| compared.get_mut("to"))
                .filter(|to| names_bound(to))
            {
                let amount: Amount = serde_json::from_value(to.clone()).ok()?;
                *to = json!(scope.amount(&amount).ok()?);
            }
            for name in ["min", "max", "divide"] {
                if let Some(count) = fields.get_mut(name).filter(|count| names_bound(count)) {
                    let amount: Amount = serde_json::from_value(count.clone()).ok()?;
                    *count = json!(scope.amount(&amount).ok()?);
                }
            }
            fields
                .values_mut()
                .try_for_each(|inner| fix_bound(scope, inner))?;
        }
        _ => {}
    }
    Some(())
}

/// Whether the value reads a name the resolution bound.
pub(super) fn names_bound(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(names_bound),
        Value::Object(fields) => fields
            .iter()
            .any(|(name, inner)| name == "Bound" || names_bound(inner)),
        _ => false,
    }
}

/// The number the reflexive trigger reads as `Triggering`: how often the step before was paid, the vowels of its sticker,
/// the die this resolution rolled last ("roll a d20. When you do, ... X is the result": once the trigger is put on the
/// stack its cause alone still tells the result), else that of the event this resolution reads ("When damage is prevented this way, ~ deals that much damage").
fn amount_before(cx: &Cx<'_>) -> u32 {
    match times_before(cx).max(sticker_vowels_before(cx)) {
        0 => match cx.resolving.rolled.last() {
            Some(result) => *result,
            None => cx.scope.cause.map_or(0, |cause| cause.amount),
        },
        counted => counted,
    }
}

/// How many times the step before paid its cost when it is a payment any number of times ("When you pay this cost one
/// or more times ... that many"); 0 otherwise.
fn times_before(cx: &Cx<'_>) -> u32 {
    let position = cx.resolving.position();
    let Some((last, holder)) = position.split_last() else {
        return 0;
    };
    let Some(before) = last.checked_sub(1) else {
        return 0;
    };
    let name = super::l32a_pay_times::times_name(&[holder, &[before]].concat());
    cx.resolving
        .lets
        .iter()
        .find(|(kept, _)| *kept == name)
        .map_or(0, |(_, value)| u32::try_from(*value).unwrap_or(0))
}

/// Whether the step before this one did what it says: a `May` that was accepted and whose own steps took something,
/// a sacrifice or a removal of counters that took something. A step that reports nothing, or no step before, counts as
/// done.
fn before_was_done(cx: &Cx<'_>) -> bool {
    let position = cx.resolving.position();
    let Some((last, holder)) = position.split_last() else {
        return true;
    };
    let Some(before) = last.checked_sub(1) else {
        return true;
    };
    let before = [holder, &[before]].concat();
    was_done(cx.scope.bindings, &before).unwrap_or(true)
}

/// The unique vowels of the name sticker the step before put on when it put stickers on ("When you do, up to X target
/// creatures ..., where X is the number of unique vowels on that sticker"); 0 otherwise.
fn sticker_vowels_before(cx: &Cx<'_>) -> u32 {
    cx.resolving
        .lets
        .iter()
        .find(|(kept, _)| kept == crate::un34_stickers::VOWELS)
        .and_then(|(_, value)| u32::try_from(*value).ok())
        .unwrap_or(0)
}
