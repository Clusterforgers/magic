//! The group of a restriction from a resolved spell or ability, which stays open (CR 611.2c): "creatures can't block this
//! turn" changes no characteristic and no controller, so it also covers a creature that arrives or changes later.

use mtg_cards::modify::{Duration, Modification as Wanted};
use mtg_cards::refs::{Pred, Ref, Selector as PickSelector, TargetSpec};
use mtg_cards::value::Amount;
use serde_json::{Value, json};

use super::continuous::r110_seat_of;
use crate::effects::Selector;
use crate::resolve::{Cx, Scope};

/// The names of references and amounts that only the resolution can read: a group that keeps one after `fix` can't stay
/// open and keeps the objects it named.
const OF_THE_RESOLUTION: [&str; 12] = [
    "Target",
    "Bound",
    "ChosenAs",
    "Triggering",
    "TriggeringPlayer",
    "TriggeringFirst",
    "Dealer",
    "Against",
    "Paid",
    "Defending",
    "ModesChooser",
    "X",
];

/// The open group `wanted` applies to, with the players, objects and numbers the resolution knows written in; `None` when
/// the change keeps the objects it named as it began: it changes characteristics or a controller, its group is no group
/// of creatures ("detain each nonland permanent", CR 701.35a) or it names the objects one by one ("those creatures").
pub(super) fn open_group(
    cx: &Cx<'_>,
    affected: &Ref,
    wanted: &Wanted,
    duration: &Duration,
) -> Option<Selector> {
    let Ref::Each(group) = affected else {
        return None;
    };
    let open = match wanted {
        Wanted::CantAttack
        | Wanted::CantAttackYou(_)
        | Wanted::CantBlock
        | Wanted::CanBlockOnly(_)
        | Wanted::CantBeBlocked
        | Wanted::CantBeBlockedBy(_)
        | Wanted::MinBlockers(_) => {
            *duration != Duration::DuringItsControllersNextTurn && names_creatures(group)
        }
        // "Lands you control don't untap during your next untap step" waits for the step of one player.
        Wanted::DoesntUntap => {
            *duration == Duration::NextUntapStep && group.0.iter().any(held_by_one)
        }
        _ => false,
    };
    if !open {
        return None;
    }
    let mut value = serde_json::to_value(group).ok()?;
    fix(&cx.scope, &mut value)?;
    if of_the_resolution(&value) {
        return None;
    }
    Some(Selector::Matching {
        what: serde_json::from_value(value).ok()?,
        controller: cx.controller(),
        source: cx.scope.source,
    })
}

/// The targets of a reflexive trigger with the names this resolution bound written in ("target creature with power less
/// than or equal to that creature's power"): they are announced later, when nothing reads those names.
pub(super) fn fixed_targets(cx: &Cx<'_>, targets: &[TargetSpec]) -> Vec<TargetSpec> {
    let fixed = serde_json::to_value(targets).ok().and_then(|mut value| {
        fix_bound(&cx.scope, &mut value)?;
        serde_json::from_value(value).ok()
    });
    fixed.unwrap_or_else(|| targets.to_vec())
}

/// Writes in each comparison and controller that reads a bound name; `None` when one can't be read.
fn fix_bound(scope: &Scope<'_>, value: &mut Value) -> Option<()> {
    match value {
        Value::Array(items) => items.iter_mut().try_for_each(|item| fix_bound(scope, item)),
        Value::Object(fields) => {
            let read = ["Compare", "ControlledBy"]
                .iter()
                .any(|name| fields.len() == 1 && fields.get(*name).is_some_and(names_bound));
            if read {
                return fix(scope, value);
            }
            fields
                .values_mut()
                .try_for_each(|inner| fix_bound(scope, inner))
        }
        _ => Some(()),
    }
}

/// Whether the value reads a name the resolution bound.
fn names_bound(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(names_bound),
        Value::Object(fields) => fields
            .iter()
            .any(|(name, inner)| name == "Bound" || names_bound(inner)),
        _ => false,
    }
}

/// Whether the group is one of creatures, described and not named one by one.
fn names_creatures(group: &PickSelector) -> bool {
    group.0.iter().any(|pred| {
        matches!(
            pred,
            Pred::Type(mtg_core::card::CardType::Creature) | Pred::Subtype(_)
        )
    }) && !group.0.iter().any(|pred| matches!(pred, Pred::Is(_)))
}

/// Whether the quality names what one player controls.
fn held_by_one(pred: &Pred) -> bool {
    matches!(
        pred,
        Pred::ControlledBy(Ref::You | Ref::Target(_) | Ref::Bound(_))
    )
}

/// Writes in what the references and amounts of the group name now; `None` when one can't be read.
fn fix(scope: &Scope<'_>, value: &mut Value) -> Option<()> {
    match value {
        Value::Array(items) => items.iter_mut().try_for_each(|item| fix(scope, item)),
        Value::Object(fields) => {
            if fields.len() == 1 {
                if let Some(named) = fields.get("ControlledBy") {
                    let who: Ref = serde_json::from_value(named.clone()).ok()?;
                    if matches!(who, Ref::You | Ref::Opponents | Ref::EachPlayer) {
                        return Some(());
                    }
                    let seats: Option<Vec<Value>> = scope
                        .players(&who)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|player| {
                            r110_seat_of(player)
                                .map(|seat| json!({ "ControlledBy": { "R110Seat": seat } }))
                        })
                        .collect();
                    let mut seats = seats?;
                    *value = if seats.len() == 1 {
                        seats.remove(0)
                    } else {
                        json!({ "AnyOf": seats })
                    };
                    return Some(());
                }
                if let Some(named) = fields.get("Is") {
                    let who: Ref = serde_json::from_value(named.clone()).ok()?;
                    let objects: Vec<Value> = scope
                        .objects(&who)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|object| {
                            json!({ "Is": { "R6072Source": { "id": object.id, "counter": object.counter } } })
                        })
                        .collect();
                    *value = json!({ "AnyOf": objects });
                    return Some(());
                }
                if let Some(Value::Object(compared)) = fields.get_mut("Compare")
                    && let Some(to) = compared.get_mut("to")
                {
                    if !to.is_number() {
                        let amount: Amount = serde_json::from_value(to.clone()).ok()?;
                        *to = json!(scope.amount(&amount).ok()?);
                    }
                    return Some(());
                }
            }
            fields.values_mut().try_for_each(|inner| fix(scope, inner))
        }
        _ => Some(()),
    }
}

/// Whether the value still names something only the resolution can read.
fn of_the_resolution(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(of_the_resolution),
        Value::Object(fields) => fields.iter().any(|(name, inner)| {
            OF_THE_RESOLUTION.contains(&name.as_str()) || of_the_resolution(inner)
        }),
        Value::String(word) => OF_THE_RESOLUTION.contains(&word.as_str()),
        _ => false,
    }
}
