//! The reflexive "When you do," (CR 603.12) read into a `Reflexive` step with its own targets, after "sacrifice it", a "you may"
//! step, "surveil N", "scry N" and a payment. "If you do," after such a step is an `If` of `Performed`. "Put a +1/+1 counter on ~, then it
//! fights up to one target creature" is the two steps in one sentence. The writer adds the wordings to `variants`.

use super::effects::sentence;
use super::render::variants;
use super::tokens::Reader;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Ref, TargetSpec};
use crate::seek::Seek as _;
use crate::value::Condition;

/// What the step before "When you do" is: a sacrifice, which the follow-up depends on, or a keyword action that is always done.
enum W20bLink {
    /// The follow-up runs when the sacrifice took something away.
    Performed,
    /// The follow-up runs after the step.
    Sequence,
}

/// The kind of link the step before offers.
fn w20b_link_of(step: &Effect) -> Option<W20bLink> {
    match step {
        // A choice the player made counts too (CR 603.12): "you may tap it. When you do, destroy target creature".
        // Not "you may exile this card" though: after the card left the battlefield it is a new object there.
        Effect::May { effects, .. }
            if effects.iter().any(|inner| {
                matches!(
                    inner,
                    Effect::Exile {
                        what: Ref::This,
                        ..
                    }
                )
            }) =>
        {
            None
        }
        Effect::Sacrifice { .. } | Effect::Discard { .. } | Effect::May { .. } => {
            Some(W20bLink::Performed)
        }
        Effect::Surveil { .. } | Effect::Scry { .. } => Some(W20bLink::Sequence),
        _ => None,
    }
}

/// "When you do, S." after "sacrifice it", "surveil 4" or "scry 2": every sentence that follows is the reflexive trigger.
pub(super) fn w20b_when_you_do(r: &mut Reader<'_>, effects: &mut Vec<Effect>) -> Option<()> {
    let link = w20b_link_of(effects.last()?)?;
    let reflexive = r.words("when you do");
    (reflexive || (matches!(link, W20bLink::Performed) && r.words("if you do"))).then_some(())?;
    r.punct(',').then_some(())?;
    let from = r.targets.len();
    let mut then = Vec::new();
    loop {
        sentence(r, &mut then).then_some(())?;
        if r.end() {
            break;
        }
    }
    // A trigger of its own, whose targets are chosen when it goes on the stack, after the step (CR 603.12).
    if reflexive {
        let trigger = w20b_trigger(r, from, &then)?;
        effects.push(trigger);
        return Some(());
    }
    // After a discard only the trigger with targets reads.
    (!matches!(effects.last(), Some(Effect::Discard { .. }))).then_some(())?;
    effects.push(Effect::If {
        condition: Condition::Performed,
        then,
        otherwise: Vec::new(),
    });
    Some(())
}

/// The reflexive trigger of steps whose targets the reader took since it held `from`: the targets move into the trigger
/// and count from 0 there.
pub(super) fn w20b_trigger(r: &mut Reader<'_>, from: usize, steps: &[Effect]) -> Option<Effect> {
    let by = -i64::try_from(from).ok()?;
    let mut value = serde_json::to_value((&r.targets[from..], steps)).ok()?;
    crate::assemble::shift_targets(&mut value, by).then_some(())?;
    let (targets, effects) = serde_json::from_value(value).ok()?;
    r.targets.truncate(from);
    Some(Effect::Reflexive {
        targets,
        effects,
        condition: None,
    })
}

/// "If you do" or, for a follow-up that chooses a target, "When you do" after a payment: whether it was the reflexive one.
pub(super) fn w20b_payment_link(r: &mut Reader<'_>) -> Option<bool> {
    let reflexive = if r.words("when you do") {
        true
    } else {
        r.need("if you do")?;
        false
    };
    r.punct(',').then_some(())?;
    Some(reflexive)
}

/// "Put a +1/+1 counter on ~, then it fights up to one target creature defending player controls.": the counter and the
/// fight of the card that got it.
pub(super) fn w20b_counter_then_fight(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    let mut effects = super::counters::put(r)?;
    matches!(
        effects.as_slice(),
        [Effect::PutCounters { on: Ref::This, .. }]
    )
    .then_some(())?;
    r.punct(',').then_some(())?;
    r.need("then")?;
    let before = r.it.replace(Ref::This);
    let fight = super::actions::fight(r);
    r.it = before;
    let fight = fight?;
    matches!(
        fight.as_slice(),
        [Effect::Fight {
            what: Ref::This,
            ..
        }]
    )
    .then_some(())?;
    effects.extend(fight);
    Some(effects)
}

/// The wordings the data of an ability also has when the reflexive link is spoken.
pub(super) fn w20b_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let effects = ability.effects();
    let mut more: Vec<String> = Vec::new();
    if w20b_has_fight_after_counter(effects) {
        for text in texts.iter() {
            for (written, said) in [
                (". ~ fights ", ", then it fights "),
                (", then ~ fights ", ", then it fights "),
            ] {
                if text.matches(written).count() == 1 {
                    more.push(text.replacen(written, said, 1));
                }
            }
        }
    }
    texts.extend(more);
    texts.extend(w20b_sacrifice_texts(ability));
}

/// A counter on the card then a fight of the card, in the steps or in the steps of a payment.
fn w20b_has_fight_after_counter(effects: &[Effect]) -> bool {
    let steps = match effects {
        [Effect::Pay { paid, .. }] => paid.as_slice(),
        other => other,
    };
    matches!(
        steps,
        [
            Effect::PutCounters { on: Ref::This, .. },
            Effect::Fight {
                what: Ref::This,
                ..
            }
        ]
    )
}

/// "S. If you do, T." for a sacrifice S and the steps T that depend on it: the steps after the
/// link are worded as a spell of their own, as the renderers write a search only as a step of an ability.
fn w20b_sacrifice_texts(ability: &Ability) -> Vec<String> {
    let [
        sacrifice @ (Effect::Sacrifice { .. } | Effect::Discard { .. }),
        Effect::If {
            condition: Condition::Performed,
            then,
            otherwise,
        },
    ] = ability.effects()
    else {
        return Vec::new();
    };
    let mut head = ability.clone();
    match &mut head {
        Ability::Triggered { effects, .. } if otherwise.is_empty() => {
            *effects = vec![sacrifice.clone()];
        }
        _ => return Vec::new(),
    }
    let tail = Ability::Spell {
        targets: Vec::new(),
        effects: then.clone(),
    };
    let mut texts = Vec::new();
    for first in variants(&head) {
        for body in variants(&tail) {
            texts.push(format!("{first} If you do, {}", w20b_lowered(&body)));
        }
    }
    texts
}

/// The sentence with its first letter in lower case.
fn w20b_lowered(sentence: &str) -> String {
    let mut letters = sentence.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}

/// The text with "When you do, " after the sentence of the keyword action ("surveil 4. You may return ..."): the next
/// sentence starts in lower case.
fn w20b_after_action(text: &str, action: &str) -> Option<String> {
    let at = text.find(action)?;
    let rest = &text[at + action.len()..];
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    (digits > 0).then_some(())?;
    let tail = rest[digits..].strip_prefix(". ")?;
    let mut chars = tail.chars();
    let first = chars.next()?;
    let head = &text[..at + action.len() + digits];
    Some(format!(
        "{head}. When you do, {}{}",
        first.to_lowercase(),
        chars.as_str()
    ))
}

/// Which step the reflexive trigger of an ability follows.
enum W20bAfter {
    /// A payment whose `paid` steps are the trigger.
    Payment,
    /// A sacrifice.
    Sacrifice,
    /// A surveil or a scry.
    Action,
}

/// The wordings of an ability with a reflexive trigger: those of the same steps with the trigger's targets chosen with
/// the ability, where the link "If you do" is "When you do". `None` for an ability with no such trigger.
pub(super) fn w20b_variants(
    ability: &Ability,
    wordings: fn(&Ability) -> Vec<String>,
) -> Option<Vec<String>> {
    let (flat, after) = w20b_flattened(ability)?;
    let texts = wordings(&flat);
    let mut out = Vec::new();
    for text in &texts {
        match after {
            W20bAfter::Payment | W20bAfter::Sacrifice => {
                if text.matches(". If you do, ").count() == 1 {
                    out.push(text.swap_once(". If you do, ", ". When you do, "));
                }
            }
            W20bAfter::Action => {
                out.extend(w20b_after_action(text, "surveil "));
                out.extend(w20b_after_action(text, "scry "));
            }
        }
    }
    Some(out)
}

/// The ability with the targets of its reflexive trigger among its own and the steps of the trigger in its place.
fn w20b_flattened(ability: &Ability) -> Option<(Ability, W20bAfter)> {
    let mut effects = ability.effects().to_vec();
    let mut targets = ability.targets().to_vec();
    let found = effects
        .iter()
        .enumerate()
        .find_map(|(at, effect)| match effect {
            Effect::Pay {
                who: Ref::You,
                paid,
                unpaid,
                ..
            } if unpaid.is_empty() => match paid.as_slice() {
                [Effect::Reflexive { .. }] => Some((at, W20bAfter::Payment)),
                _ => None,
            },
            Effect::Reflexive { .. } => match effects.get(at.checked_sub(1)?)? {
                Effect::Sacrifice { .. } | Effect::Discard { .. } | Effect::May { .. } => {
                    Some((at, W20bAfter::Sacrifice))
                }
                Effect::Surveil { .. } | Effect::Scry { .. } => Some((at, W20bAfter::Action)),
                _ => None,
            },
            _ => None,
        });
    let (at, after) = found?;
    let trigger = match (&effects[at], &after) {
        (Effect::Pay { paid, .. }, W20bAfter::Payment) => paid.first()?.clone(),
        (other, _) => other.clone(),
    };
    let Effect::Reflexive {
        targets: own,
        effects: steps,
        condition: None,
    } = trigger
    else {
        return None;
    };
    let by = i64::try_from(targets.len()).ok()?;
    let mut value = serde_json::to_value((&own, &steps)).ok()?;
    crate::assemble::shift_targets(&mut value, by).then_some(())?;
    let (own, steps): (Vec<TargetSpec>, Vec<Effect>) = serde_json::from_value(value).ok()?;
    targets.extend(own);
    match (&mut effects[at], &after) {
        (Effect::Pay { paid, .. }, W20bAfter::Payment) => *paid = steps,
        (step, W20bAfter::Sacrifice) => {
            *step = Effect::If {
                condition: Condition::Performed,
                then: steps,
                otherwise: Vec::new(),
            };
        }
        _ => {
            effects.splice(at..=at, steps);
        }
    }
    let mut flat = ability.clone();
    match &mut flat {
        Ability::Spell {
            targets: t,
            effects: e,
        }
        | Ability::Activated {
            targets: t,
            effects: e,
            ..
        }
        | Ability::Loyalty {
            targets: t,
            effects: e,
            ..
        }
        | Ability::Triggered {
            targets: t,
            effects: e,
            ..
        } => {
            *t = targets;
            *e = effects;
        }
        _ => return None,
    }
    Some((flat, after))
}
