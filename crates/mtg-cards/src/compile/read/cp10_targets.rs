//! cp10: targets chosen only under a condition, said as the print says them. A target whose number a condition picks
//! (a kicked spell's, a promised gift's, a paid additional cost's) is named in the step under that condition: "Destroy
//! target creature or planeswalker with mana value 2 or less. If this spell was kicked, instead destroy target creature
//! or planeswalker.", "Exile target artifact or enchantment. If this spell was kicked, exile target nonland permanent
//! instead."; one target the condition makes two is another target ("Return target nonland permanent to its owner's
//! hand. If this spell was kicked, return another target nonland permanent to its owner's hand."), and a target the
//! condition gives another count is that count instead ("If this spell was kicked, instead return two target creature
//! cards from your graveyard to your hand."). The writers word the ability with every target chosen always and the
//! steps on each under the condition it is chosen by, with the condition's words of cp7.

use crate::compile::read::ability_json::{ability_of, value_of};
use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use serde_json::{Value, json};

use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Bounds, Pred, Ref, TargetSpec, Targetable};
use crate::value::{Amount, Condition};

/// The most wordings of one twin kept.
const CP10_TARGET_TEXTS: usize = 256;

/// When a target is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Guard {
    /// Always.
    Always,
    /// Only when the condition holds.
    Held,
    /// Only when it does not.
    Unheld,
}

/// Adds the wordings of an ability whose targets a condition picks, when no writer words it.
pub(super) fn cp10_target_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    // Only an ability asked from outside the writers, as cp7 words its condition there.
    if !texts.is_empty() || !super::written_memo::outer() {
        return;
    }
    let picked = ability
        .targets()
        .iter()
        .any(|spec| condition_of(&spec.bounds).is_some());
    if !picked {
        return;
    }
    let mut found = Vec::new();
    for twin in twins(ability) {
        let mut said: Vec<String> = written(&twin).into_iter().take(CP10_TARGET_TEXTS).collect();
        super::cp7_placements::cp7_placement_wordings(&twin, written, true, &mut said);
        for text in said {
            let again = source_again(&text);
            found.add_new([Some(text), again].into_iter().flatten());
        }
    }
    texts.extend(found);
}

/// The condition a number of targets depends on, when one does.
fn condition_of(bounds: &Bounds) -> Option<&Condition> {
    when_of(&bounds.min).or_else(|| bounds.max.as_ref().and_then(when_of))
}

/// The condition an amount depends on, when it is one of two.
fn when_of(amount: &Amount) -> Option<&Condition> {
    match amount {
        Amount::When { condition, .. } => Some(condition),
        _ => None,
    }
}

/// The number when the condition holds or not.
fn branch(amount: &Amount, held: bool) -> Amount {
    match amount {
        Amount::When {
            then, otherwise, ..
        } => {
            if held {
                (**then).clone()
            } else {
                (**otherwise).clone()
            }
        }
        other => other.clone(),
    }
}

/// The bounds when the condition holds or not.
fn bounds_when(bounds: &Bounds, held: bool) -> Bounds {
    Bounds {
        min: branch(&bounds.min, held),
        max: bounds.max.as_ref().map(|max| branch(max, held)),
    }
}

/// The bounds, with "up to" as many targets as the amount divided among them said as "any number": each takes a part of
/// it (CR 601.2d).
fn divided(spec: &TargetSpec, bounds: Bounds, held: bool) -> Bounds {
    let all = spec.divide.as_ref().map(|amount| branch(amount, held));
    if bounds.min == Amount::Fixed(0) && bounds.max.is_some() && bounds.max == all {
        return Bounds::up_to(None);
    }
    bounds
}

/// Whether no target is chosen with these bounds.
fn none(bounds: &Bounds) -> bool {
    bounds.min == Amount::Fixed(0) && bounds.max == Some(Amount::Fixed(0))
}

/// The forms of the ability with every target chosen always and the steps on each under the condition it is chosen
/// by: one form for targets each chosen under the condition or its opposite, two for one target whose count the
/// condition picks (another target, and the other count instead).
fn twins(ability: &Ability) -> Vec<Ability> {
    let targets = ability.targets();
    let Some(condition) = targets.iter().find_map(|spec| condition_of(&spec.bounds)) else {
        return Vec::new();
    };
    // One condition picks every number.
    if targets
        .iter()
        .any(|spec| condition_of(&spec.bounds).is_some_and(|other| other != condition))
    {
        return Vec::new();
    }
    let mut guards = Vec::new();
    let mut plain = Vec::new();
    let mut counted = None;
    for (at, spec) in targets.iter().enumerate() {
        if condition_of(&spec.bounds).is_none() {
            guards.push(Guard::Always);
            plain.push(spec.clone());
            continue;
        }
        let (held, unheld) = (
            bounds_when(&spec.bounds, true),
            bounds_when(&spec.bounds, false),
        );
        let mut chosen = spec.clone();
        match (none(&held), none(&unheld)) {
            (false, true) => {
                guards.push(Guard::Held);
                chosen.bounds = divided(spec, held, true);
            }
            (true, false) => {
                guards.push(Guard::Unheld);
                chosen.bounds = divided(spec, unheld, false);
            }
            (false, false) if targets.len() == 1 => {
                counted = Some((at, held, unheld));
                guards.push(Guard::Always);
            }
            _ => return Vec::new(),
        }
        plain.push(chosen);
    }
    if let Some((_, held, unheld)) = counted {
        return counted_twins(ability, condition, &plain[0], &held, &unheld);
    }
    guarded_twin(ability, condition, &guards, plain)
        .into_iter()
        .collect()
}

/// The form for targets each chosen always, under the condition or under its opposite: the steps on a target of a
/// condition under it, the steps of a step under the condition already taken out of it.
fn guarded_twin(
    ability: &Ability,
    condition: &Condition,
    guards: &[Guard],
    plain: Vec<TargetSpec>,
) -> Option<Ability> {
    let mut steps: Vec<(Guard, Effect)> = Vec::new();
    for effect in ability.effects() {
        match effect {
            Effect::If {
                condition: own,
                then,
                otherwise,
            } if own == condition => {
                steps.extend(then.iter().map(|step| (Guard::Held, step.clone())));
                steps.extend(otherwise.iter().map(|step| (Guard::Unheld, step.clone())));
            }
            Effect::If {
                condition: Condition::Not(own),
                then,
                otherwise,
            } if **own == *condition => {
                steps.extend(then.iter().map(|step| (Guard::Unheld, step.clone())));
                steps.extend(otherwise.iter().map(|step| (Guard::Held, step.clone())));
            }
            step => steps.push((Guard::Always, step.clone())),
        }
    }
    // Each step takes the guard of the targets it acts on; a step on targets of both guards has none.
    for (guard, step) in &mut steps {
        let mut own: Option<Guard> = None;
        let named: Vec<Guard> = named_targets(step)
            .into_iter()
            .map(|index| guards.get(index).copied())
            .collect::<Option<_>>()?;
        // A step on a target chosen always and on one chosen under the condition acts on the first either way.
        if named.contains(&Guard::Always) && named.iter().any(|guard| *guard != Guard::Always) {
            return None;
        }
        for target in named {
            if target == Guard::Always {
                continue;
            }
            match own {
                Some(other) if other != target => return None,
                _ => own = Some(target),
            }
        }
        if let Some(own) = own {
            if *guard != Guard::Always && *guard != own {
                return None;
            }
            *guard = own;
        }
    }
    let effects = regrouped(condition, steps);
    with(ability, plain, effects)
}

/// The two forms for one target whose count the condition picks: another target under the condition when it makes one
/// target two, and each count's target in its branch.
fn counted_twins(
    ability: &Ability,
    condition: &Condition,
    spec: &TargetSpec,
    held: &Bounds,
    unheld: &Bounds,
) -> Vec<Ability> {
    let one = Bounds::default();
    let two = Bounds::exactly(&Amount::Fixed(2));
    let on_it: Vec<Effect> = ability.effects().to_vec();
    // Every step acts on the target, so the steps on the second target are all the steps again.
    if on_it.iter().any(|step| !named_targets(step).contains(&0)) {
        return Vec::new();
    }
    let on_second: Option<Vec<Effect>> = on_it.iter().map(|step| retargeted(step, 1)).collect();
    let mut out = Vec::new();
    let Some(on_second) = on_second else {
        return out;
    };
    let branched = |first: &TargetSpec, second: &TargetSpec, effects: Vec<Effect>| {
        with(ability, vec![first.clone(), second.clone()], effects)
    };
    // "X target creature. If C, X another target creature.": one more target, other than the first.
    if *unheld == one
        && *held == two
        && let Some(other) = another(spec)
    {
        let mut first = spec.clone();
        first.bounds = one.clone();
        let mut effects = on_it.clone();
        effects.push(Effect::If {
            condition: condition.clone(),
            then: on_second.clone(),
            otherwise: Vec::new(),
        });
        out.extend(branched(&first, &other, effects));
    }
    // "X target creature. If C, instead X two target creatures.": the count of each branch.
    let mut first = spec.clone();
    first.bounds = unheld.clone();
    let mut second = spec.clone();
    second.bounds = held.clone();
    let effects = vec![Effect::If {
        condition: condition.clone(),
        then: on_second,
        otherwise: on_it,
    }];
    out.extend(branched(&first, &second, effects));
    out
}

/// "Another target" of what the target may be: other than the first one.
fn another(spec: &TargetSpec) -> Option<TargetSpec> {
    let mut other = spec.clone();
    other.bounds = Bounds::default();
    other.what = match &spec.what {
        Targetable::Object(selector) => {
            let mut selector = selector.clone();
            selector
                .0
                .push(Pred::Not(Box::new(Pred::Is(Ref::Target(0)))));
            Targetable::Object(selector)
        }
        Targetable::AnyTarget | Targetable::Player => Targetable::Another {
            what: Box::new(spec.what.clone()),
            earlier: vec![0],
        },
        _ => return None,
    };
    Some(other)
}

/// The step with the first target named as the target `index`.
fn retargeted(step: &Effect, index: u8) -> Option<Effect> {
    let mut value = serde_json::to_value(step).ok()?;
    swap_target(&mut value, index);
    serde_json::from_value(value).ok()
}

/// Every `Target(0)` of the value as `Target(index)`.
fn swap_target(value: &mut Value, index: u8) {
    match value {
        Value::Object(map) => {
            if map.len() == 1 && map.get("Target") == Some(&json!(0)) {
                map.insert("Target".to_owned(), json!(index));
                return;
            }
            map.values_mut().for_each(|child| swap_target(child, index));
        }
        Value::Array(list) => list.iter_mut().for_each(|child| swap_target(child, index)),
        _ => {}
    }
}

/// The indices of the targets a step names.
fn named_targets(step: &Effect) -> Vec<usize> {
    fn walk(value: &Value, found: &mut Vec<usize>) {
        match value {
            Value::Object(map) => {
                if map.len() == 1
                    && let Some(index) = map.get("Target").and_then(Value::as_u64)
                    && let Ok(index) = usize::try_from(index)
                {
                    found.push(index);
                    return;
                }
                map.values().for_each(|child| walk(child, found));
            }
            Value::Array(list) => list.iter().for_each(|child| walk(child, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    if let Ok(value) = serde_json::to_value(step) {
        walk(&value, &mut found);
    }
    found
}

/// The steps with each run under the condition, and a run under its opposite beside it, as one conditional step.
fn regrouped(condition: &Condition, steps: Vec<(Guard, Effect)>) -> Vec<Effect> {
    let mut out: Vec<Effect> = Vec::new();
    let mut held: Vec<Effect> = Vec::new();
    let mut unheld: Vec<Effect> = Vec::new();
    let flush = |out: &mut Vec<Effect>, held: &mut Vec<Effect>, unheld: &mut Vec<Effect>| {
        if held.is_empty() && unheld.is_empty() {
            return;
        }
        let (then, otherwise) = (std::mem::take(held), std::mem::take(unheld));
        out.push(if then.is_empty() {
            Effect::If {
                condition: Condition::Not(Box::new(condition.clone())),
                then: otherwise,
                otherwise: Vec::new(),
            }
        } else {
            Effect::If {
                condition: condition.clone(),
                then,
                otherwise,
            }
        });
    };
    for (guard, step) in steps {
        match guard {
            Guard::Always => {
                flush(&mut out, &mut held, &mut unheld);
                out.push(step);
            }
            Guard::Held => held.push(step),
            Guard::Unheld => unheld.push(step),
        }
    }
    flush(&mut out, &mut held, &mut unheld);
    out
}

/// The ability with these targets and steps.
fn with(ability: &Ability, targets: Vec<TargetSpec>, effects: Vec<Effect>) -> Option<Ability> {
    let mut value = value_of(ability)?;
    let head = value.as_object()?.keys().next()?.clone();
    value[&head]["targets"] = serde_json::to_value(targets).ok()?;
    value[&head]["effects"] = serde_json::to_value(effects).ok()?;
    ability_of(&value).ok()
}

/// The wording with the source said again as "it" in the step under a condition: "If this spell was kicked, it deals 3
/// damage to another target."
fn source_again(text: &str) -> Option<String> {
    let at = text.place_of(", ~ ")?;
    text[..at].contains("~ ").then_some(())?;
    Some(format!("{}, it {}", &text[..at], &text[at + 4..]))
}
