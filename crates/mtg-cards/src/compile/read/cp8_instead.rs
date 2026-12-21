//! cp8: a change of power and toughness whose amount changes under one condition (`Amount::When`), said as the print
//! says it: the change with the amount it has otherwise, then a sentence of the other amount with "instead" and the
//! changed object said again ("Equipped creature gets +1/+0. It gets +3/+1 instead as long as an opponent has eight or
//! more cards in their graveyard.", "Equipped creature gets +1/+1. If it's a Warrior, it gets +2/+1 instead.", "Target
//! creature gets -1/-0 until end of turn. It gets -4/-0 until end of turn instead if you control an outlaw."). A count
//! of one object of a kind added to a number is the same change under the condition that the object is of that kind
//! ("If that land is a Swamp, those creatures get +2/+0 until end of turn instead.").

use crate::ability::Ability;
use crate::effect::Effect;
use crate::modify::Modification;
use crate::refs::{Ref, ZoneKind};
use crate::value::{Amount, Cmp, Condition};

/// The most wordings of the change taken before the sentence with "instead" is added.
const CP8_TAKE: usize = 6;

/// The most wordings of a resolving ability taken before the sentence with "instead" is added after its step.
const CP8_FIRST: usize = 3;

/// The most wordings of a condition tried.
const CP8_WORDS: usize = 48;

/// The wordings of a static ability or a resolving step whose change of power and toughness depends on one condition.
pub(super) fn cp8_instead_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let mut found = Vec::new();
    static_texts(ability, written, &mut found);
    step_texts(ability, written, &mut found);
    for text in found {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// A change of power and toughness split by its one condition.
struct Split {
    /// The condition the other amounts hold under.
    condition: Condition,
    /// The change it has otherwise.
    base: (Amount, Amount),
    /// The change while the condition holds.
    other: (Amount, Amount),
}

/// The change split by the one condition its amounts depend on; a side with no condition keeps its amount.
fn split_change(power: &Amount, toughness: &Amount) -> Option<Split> {
    let sides = [split(power), split(toughness)];
    let condition = sides
        .iter()
        .flatten()
        .map(|(held, ..)| held)
        .next()?
        .clone();
    if sides.iter().flatten().any(|(held, ..)| *held != condition) {
        return None;
    }
    let side = |amount: &Amount, parts: &Option<(Condition, Amount, Amount)>| match parts {
        Some((_, then, otherwise)) => Some((then.clone(), otherwise.clone())),
        None => (!has_when(amount)).then(|| (amount.clone(), amount.clone())),
    };
    let (power_then, power_otherwise) = side(power, &sides[0])?;
    let (toughness_then, toughness_otherwise) = side(toughness, &sides[1])?;
    Some(Split {
        condition,
        base: (power_otherwise, toughness_otherwise),
        other: (power_then, toughness_then),
    })
}

/// One amount as its condition and the numbers it has when the condition holds and otherwise.
fn split(amount: &Amount) -> Option<(Condition, Amount, Amount)> {
    match amount {
        Amount::When {
            condition,
            then,
            otherwise,
        } => {
            let then = fixed(then)?;
            let otherwise = fixed(otherwise)?;
            Some(((**condition).clone(), then, otherwise))
        }
        Amount::Times { by: -1, of } => {
            let (condition, then, otherwise) = split(of)?;
            Some((condition, negated(&then)?, negated(&otherwise)?))
        }
        // "1 plus the number of Swamps among that land": one object counted is whether it is of the kind.
        Amount::Sum(parts) => match parts.as_slice() {
            [Amount::CountOf { of, filter }, Amount::Fixed(number)]
            | [Amount::Fixed(number), Amount::CountOf { of, filter }]
                if one_object(of) =>
            {
                let condition = Condition::CountOf {
                    subject: of.clone(),
                    selector: filter.clone(),
                    op: Cmp::Ge,
                    right: Amount::Fixed(1),
                };
                Some((condition, Amount::Fixed(number + 1), Amount::Fixed(*number)))
            }
            _ => None,
        },
        _ => None,
    }
}

/// A number the change says as it is.
fn fixed(amount: &Amount) -> Option<Amount> {
    matches!(amount, Amount::Fixed(_)).then(|| amount.clone())
}

/// The number with the other sign.
fn negated(amount: &Amount) -> Option<Amount> {
    match amount {
        Amount::Fixed(number) => Some(Amount::Fixed(-number)),
        _ => None,
    }
}

/// Whether the amount depends on a condition anywhere in it.
fn has_when(amount: &Amount) -> bool {
    serde_json::to_string(amount).is_ok_and(|text| text.contains("\"When\""))
}

/// Whether the reference names one object, which a count of it of a kind tells apart.
fn one_object(of: &Ref) -> bool {
    matches!(
        of,
        Ref::Triggering
            | Ref::TriggeringFirst
            | Ref::Target(_)
            | Ref::This
            | Ref::Attached
            | Ref::Dealer
    )
}

/// The change in the print's figures: "+3/+1", "-6/-0", "+0/+3"; a zero takes the sign of the other figure. No change at all is
/// none: the print says the change only under its condition, with "if" and no "instead".
fn figures(power: &Amount, toughness: &Amount) -> Option<String> {
    let (Amount::Fixed(power), Amount::Fixed(toughness)) = (power, toughness) else {
        return None;
    };
    if *power == 0 && *toughness == 0 {
        return None;
    }
    let sign = |number: i32, other: i32| {
        if number < 0 || (number == 0 && other < 0) {
            '-'
        } else {
            '+'
        }
    };
    Some(format!(
        "{}{}/{}{}",
        sign(*power, *toughness),
        power.abs(),
        sign(*toughness, *power),
        toughness.abs()
    ))
}

/// A static ability that changes power and toughness by amounts under one condition: the static with the amounts it
/// has otherwise, then "It gets +3/+1 instead as long as ..." or "If it's a Warrior, it gets +2/+1 instead."
fn static_texts(ability: &Ability, written: fn(&Ability) -> Vec<String>, found: &mut Vec<String>) {
    let Ability::Static {
        affected,
        mods,
        condition: None,
        defining: false,
        from,
    } = ability
    else {
        return;
    };
    let [Modification::ModifyPT { power, toughness }] = mods.as_slice() else {
        return;
    };
    let Some(split) = split_change(power, toughness) else {
        return;
    };
    let (Some(base_figures), Some(other_figures)) = (
        figures(&split.base.0, &split.base.1),
        figures(&split.other.0, &split.other.1),
    ) else {
        return;
    };
    let base = Ability::Static {
        affected: affected.clone(),
        mods: vec![Modification::ModifyPT {
            power: split.base.0.clone(),
            toughness: split.base.1.clone(),
        }],
        condition: None,
        defining: false,
        from: *from,
    };
    let conditions = static_conditions(affected, &split, *from, written);
    for first in written(&base).into_iter().take(CP8_TAKE) {
        let Some(first) = first.strip_suffix('.') else {
            continue;
        };
        let plural = if first.contains(&format!(" gets {base_figures}")) {
            false
        } else if first.contains(&format!(" get {base_figures}")) {
            true
        } else {
            continue;
        };
        let (pronoun, verb) = if plural {
            ("they", "get")
        } else {
            ("it", "gets")
        };
        for condition in &conditions {
            for second in [
                format!(
                    "{} {verb} {other_figures} instead as long as {condition}.",
                    capital(pronoun)
                ),
                format!("If {condition}, {pronoun} {verb} {other_figures} instead."),
            ] {
                found.push(format!("{first}. {second}"));
            }
        }
    }
}

/// The words of the condition of a static change: cp3's, and those the writers give the static with the other change
/// under that condition, after "as long as" or between "As long as" and the comma.
fn static_conditions(
    affected: &Ref,
    split: &Split,
    from: ZoneKind,
    written: fn(&Ability) -> Vec<String>,
) -> Vec<String> {
    let mut found = Vec::new();
    for held in super::cp3_continuous::cp3_held(&split.condition) {
        found.push(held.named);
        found.extend(held.it);
    }
    let other = Ability::Static {
        affected: affected.clone(),
        mods: vec![Modification::ModifyPT {
            power: split.other.0.clone(),
            toughness: split.other.1.clone(),
        }],
        condition: Some(split.condition.clone()),
        defining: false,
        from,
    };
    for text in written(&other) {
        let text = text.trim_end_matches('.');
        let words = text
            .split_once(" as long as ")
            .map(|(_, words)| words)
            .or_else(|| {
                text.strip_prefix("As long as ")
                    .and_then(|rest| rest.split_once(", ").map(|(words, _)| words))
            });
        found.extend(words.map(str::to_owned));
    }
    let mut unique = Vec::new();
    for words in found {
        if !unique.contains(&words) {
            unique.push(words);
        }
    }
    unique
}

/// The words of the condition of a resolving step's change: dt1's, and those the writers give the step with the other
/// change under an "if" of that condition, between "if" and the comma before the change.
fn step_conditions(
    ability: &Ability,
    at: usize,
    other: Effect,
    split: &Split,
    other_figures: &str,
    written: fn(&Ability) -> Vec<String>,
) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut under = ability.clone();
    if let Some(step) = under.effects_mut().and_then(|steps| steps.get_mut(at)) {
        *step = Effect::If {
            condition: split.condition.clone(),
            then: vec![other],
            otherwise: Vec::new(),
        };
    }
    for text in written(&under) {
        if found.len() >= CP8_WORDS {
            break;
        }
        let Some(place) = text.find(other_figures) else {
            continue;
        };
        let head = &text[..place];
        let Some(start) = ["If ", "if "]
            .iter()
            .filter_map(|word| head.rfind(word).map(|at| at + word.len()))
            .max()
        else {
            continue;
        };
        let rest = &head[start..];
        for end in [rest.find(", "), rest.rfind(", ")].into_iter().flatten() {
            let words = rest[..end].to_owned();
            if !found.contains(&words) {
                found.push(words);
            }
        }
    }
    for words in super::dt1_instead::condition_texts(&split.condition, ability) {
        if !found.contains(&words) && found.len() < CP8_WORDS {
            found.push(words);
        }
    }
    found
}

/// A resolving step that changes power and toughness by amounts under one condition: the ability with the amounts it
/// has otherwise, and after the step's sentence "If ..., that creature gets +4/+4 until end of turn instead.", "It gets
/// -4/-0 until end of turn instead if ..." or "If ..., instead those creatures get ...".
fn step_texts(ability: &Ability, written: fn(&Ability) -> Vec<String>, found: &mut Vec<String>) {
    for (at, effect) in ability.effects().iter().enumerate() {
        let Effect::Continuous {
            affected,
            mods,
            duration,
        } = effect
        else {
            continue;
        };
        let [Modification::ModifyPT { power, toughness }] = mods.as_slice() else {
            continue;
        };
        let Some(split) = split_change(power, toughness) else {
            continue;
        };
        let (Some(base_figures), Some(other_figures)) = (
            figures(&split.base.0, &split.base.1),
            figures(&split.other.0, &split.other.1),
        ) else {
            continue;
        };
        let mut first = ability.clone();
        if let Some(step) = first.effects_mut().and_then(|steps| steps.get_mut(at)) {
            *step = Effect::Continuous {
                affected: affected.clone(),
                mods: vec![Modification::ModifyPT {
                    power: split.base.0.clone(),
                    toughness: split.base.1.clone(),
                }],
                duration: duration.clone(),
            };
        }
        let other = Effect::Continuous {
            affected: affected.clone(),
            mods: vec![Modification::ModifyPT {
                power: split.other.0.clone(),
                toughness: split.other.1.clone(),
            }],
            duration: duration.clone(),
        };
        let conditions = step_conditions(ability, at, other, &split, &other_figures, written);
        for text in written(&first).into_iter().take(CP8_FIRST) {
            for condition in &conditions {
                found.extend(after_step(&text, &base_figures, &other_figures, condition));
            }
        }
    }
}

/// The text with the sentence of the other change after the sentence of the step that changes by `base`: the step's
/// subject said again as "it", "that creature", "they", "those creatures" or in its own words.
fn after_step(text: &str, base: &str, other: &str, condition: &str) -> Vec<String> {
    let Some(place) = text.find(base) else {
        return Vec::new();
    };
    let head = &text[..place];
    let (verb, plural) = if head.ends_with(" gets ") {
        ("gets", false)
    } else if head.ends_with(" get ") {
        ("get", true)
    } else {
        return Vec::new();
    };
    let clause_start = [". ", ", ", "— "]
        .iter()
        .filter_map(|stop| head.rfind(stop).map(|at| at + stop.len()))
        .max()
        .unwrap_or(0);
    let Some(subject) = head
        .len()
        .checked_sub(verb.len() + 2)
        .and_then(|end| head.get(clause_start..end))
    else {
        return Vec::new();
    };
    let after = &text[place + base.len()..];
    let end = after.find(". ").map_or(after.len(), |at| at + 1);
    let (tail, rest) = after.split_at(end);
    let Some(tail) = tail.strip_suffix('.') else {
        return Vec::new();
    };
    let pronouns: [&str; 2] = if plural {
        ["they", "those creatures"]
    } else {
        ["it", "that creature"]
    };
    let mut subjects: Vec<String> = pronouns.iter().map(|word| (*word).to_owned()).collect();
    subjects.push(lowered(subject));
    let mut found = Vec::new();
    // At the start of a sentence the print may say the change under the condition first and the other "Otherwise"
    // ("If you do, target creature gets +5/+5 until end of turn. Otherwise, that creature gets +3/+3 ...").
    let before = &text[..clause_start];
    if before.is_empty() || before.ends_with(". ") {
        for pronoun in pronouns {
            found.push(format!(
                "{before}If {condition}, {} {verb} {other}{tail}. Otherwise, {pronoun} {verb} {base}{tail}.{rest}",
                lowered(subject)
            ));
        }
    }
    for subject in &subjects {
        let change = format!("{subject} {verb} {other}{tail}");
        for second in [
            format!("If {condition}, {change} instead."),
            format!("{} instead if {condition}.", capital(&change)),
            format!("If {condition}, instead {change}."),
        ] {
            found.push(format!("{}{base}{tail}. {second}{rest}", &text[..place]));
        }
    }
    found
}

/// The text with its first letter in upper case.
fn capital(text: &str) -> String {
    super::render::capitalize(text)
}

/// The subject in lower case after a condition, except a name ("~") or a word that opens with a capital in the print.
fn lowered(subject: &str) -> String {
    let mut chars = subject.chars();
    match chars.next() {
        Some(first) if first.is_uppercase() && !subject.starts_with('~') => {
            first.to_lowercase().chain(chars).collect()
        }
        _ => subject.to_owned(),
    }
}
