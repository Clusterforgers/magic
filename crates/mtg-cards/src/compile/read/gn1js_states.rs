//! gn1js conditions of the game inside an effect: "If it's your main phase, ...", "If you cast this spell during your
//! main phase, ...", "If you have less life than an opponent, ...", "If you control fewer creatures than an opponent,
//! ...", and a characteristic of one object compared: "If its mana value is 4 or less, ...", "If that creature's power
//! is greater than this creature's, ...".

use super::amounts::stat_name;
use super::selectors::{Form, phrase_text};
use crate::refs::{Pred, Ref, Selector};
use crate::trigger::Step;
use crate::value::{Amount, Cmp, Condition, StatKind};

/// Whether the conditions are exactly these, in any order.
fn gn1js_same_set(held: &[Condition], wanted: &[Condition]) -> bool {
    held.len() == wanted.len() && wanted.iter().all(|condition| held.contains(condition))
}

/// A main phase: the precombat or the postcombat one, in either order.
fn gn1js_main(condition: &Condition) -> bool {
    matches!(condition, Condition::Any(phases) if gn1js_same_set(
        phases,
        &[Condition::Step(Step::Main1), Condition::Step(Step::Main2)],
    ))
}

/// "it's your main phase": on your turn, in a main phase; "you cast this spell during your main phase": the spell was
/// cast (no copy) and it is still that phase, or the same as the spell was cast (Addendum).
fn gn1js_phase_texts(condition: &Condition) -> Vec<String> {
    let cast = Condition::CountOf {
        subject: Ref::This,
        selector: Selector(vec![Pred::WasCast {
            by: None,
            from: None,
        }]),
        op: Cmp::Ge,
        right: Amount::Fixed(1),
    };
    match condition {
        Condition::All(held)
            if held.len() == 2
                && held.contains(&Condition::YourTurn)
                && held.iter().any(gn1js_main) =>
        {
            vec!["it's your main phase".to_owned()]
        }
        Condition::All(held)
            if held.len() == 3
                && held.contains(&Condition::YourTurn)
                && held.contains(&cast)
                && held.iter().any(gn1js_main) =>
        {
            vec!["you cast this spell during your main phase".to_owned()]
        }
        Condition::AsCast(inner)
            if matches!(&**inner, Condition::All(held) if held.len() == 2
                && held.contains(&Condition::YourTurn)
                && held.iter().any(gn1js_main)) =>
        {
            vec!["you cast this spell during your main phase".to_owned()]
        }
        _ => Vec::new(),
    }
}

/// "you have less life than an opponent", "an opponent has more life than you", "your life total is less than or
/// equal to half your starting life total": your life total against the opponents' or your starting one.
fn gn1js_life_texts(left: &Amount, op: Cmp, right: &Amount) -> Vec<String> {
    let texts: &[&str] = match (left, op, right) {
        (Amount::Life(Ref::You), Cmp::Lt, Amount::HighestLife(Ref::Opponents)) => &[
            "you have less life than an opponent",
            "an opponent has more life than you",
        ],
        (Amount::Life(Ref::You), Cmp::Gt, Amount::LowestLife(Ref::Opponents)) => &[
            "you have more life than an opponent",
            "an opponent has less life than you",
        ],
        (Amount::Life(Ref::You), Cmp::Le, Amount::Half { of, up: false })
            if **of == Amount::StartingLife(Ref::You) =>
        {
            &["your life total is less than or equal to half your starting life total"]
        }
        _ => &[],
    };
    texts.iter().map(|text| (*text).to_owned()).collect()
}

/// "you control fewer creatures than an opponent", "an opponent controls more lands than you": your count of a kind
/// against the largest count of an opponent (each opponent counted alone).
fn gn1js_count_texts(left: &Amount, op: Cmp, right: &Amount) -> Vec<String> {
    let (
        Amount::Count(yours),
        Amount::Largest {
            who: Ref::Opponents,
            of,
        },
    ) = (left, right)
    else {
        return Vec::new();
    };
    if yours != of || !matches!(op, Cmp::Lt) {
        return Vec::new();
    }
    let kind: Vec<Pred> =
        of.0.iter()
            .filter(|pred| **pred != Pred::ControlledBy(Ref::You))
            .cloned()
            .collect();
    if kind.len() + 1 != of.0.len() {
        return Vec::new();
    }
    let Some(kinds) = phrase_text(&Selector(kind), Form::All) else {
        return Vec::new();
    };
    vec![
        format!("you control fewer {kinds} than an opponent"),
        format!("an opponent controls more {kinds} than you"),
    ]
}

/// The words of an object whose characteristic is compared: "its", "~'s", "that spell's", "this creature's".
fn gn1js_owners(of: &Ref) -> Vec<String> {
    super::gn1js_objects::gn1js_subjects(of)
        .iter()
        .map(|subject| match subject.as_str() {
            "it" => "its".to_owned(),
            other => format!("{other}'s"),
        })
        .collect()
}

/// "4 or greater", "less than or equal to the number of Allies you control", "greater than this creature's".
fn gn1js_than(op: Cmp, to: &Amount, stat: StatKind) -> Vec<String> {
    if let Amount::Fixed(number) = to {
        return match op {
            Cmp::Ge => vec![format!("{number} or greater")],
            Cmp::Le => vec![format!("{number} or less")],
            _ => Vec::new(),
        };
    }
    let words = match op {
        Cmp::Le => "less than or equal to",
        Cmp::Ge => "greater than or equal to",
        Cmp::Lt => "less than",
        Cmp::Gt => "greater than",
        Cmp::Eq => "equal to",
        Cmp::Ne => return Vec::new(),
    };
    let amounts: Vec<String> = match to {
        // The same characteristic of another object: "greater than this creature's", "greater than ~'s power".
        Amount::Stat { of, stat: other } if *other == stat => {
            let Some(name) = stat_name(stat) else {
                return Vec::new();
            };
            gn1js_owners(of)
                .into_iter()
                .flat_map(|owner| [owner.clone(), format!("{owner} {name}")])
                .collect()
        }
        other => super::defining::value_texts(other),
    };
    amounts
        .into_iter()
        .map(|amount| format!("{words} {amount}"))
        .collect()
}

/// The comparison that holds when `op` holds with its sides swapped.
fn gn1js_swapped(op: Cmp) -> Cmp {
    match op {
        Cmp::Lt => Cmp::Gt,
        Cmp::Gt => Cmp::Lt,
        Cmp::Le => Cmp::Ge,
        Cmp::Ge => Cmp::Le,
        other => other,
    }
}

/// "its mana value is 4 or less", "that spell has mana value 5 or greater", "~'s power is 7 or greater", "its
/// toughness is less than or equal to the number of cards in your graveyard", "that creature's power is greater than
/// this creature's": a characteristic of one object compared, also with the sides swapped.
fn gn1js_stat_texts(left: &Amount, op: Cmp, right: &Amount) -> Vec<String> {
    let mut out = Vec::new();
    for (left, op, right) in [(left, op, right), (right, gn1js_swapped(op), left)] {
        let Amount::Stat { of, stat } = left else {
            continue;
        };
        let Some(name) = stat_name(*stat) else {
            continue;
        };
        let thans = gn1js_than(op, right, *stat);
        for owner in gn1js_owners(of) {
            for than in &thans {
                for verb in ["is", "was"] {
                    out.push(format!("{owner} {name} {verb} {than}"));
                }
            }
        }
        if matches!(right, Amount::Fixed(_)) {
            for subject in super::gn1js_objects::gn1js_subjects(of) {
                for than in &thans {
                    out.push(format!("{subject} has {name} {than}"));
                }
            }
        }
        // "it has the same mana value as the discarded card".
        if let (
            Cmp::Eq,
            Amount::Stat {
                of: other,
                stat: same,
            },
        ) = (op, right)
            && same == stat
        {
            for subject in super::gn1js_objects::gn1js_subjects(of) {
                for object in super::gn1js_objects::gn1js_subjects(other) {
                    out.push(format!("{subject} has the same {name} as {object}"));
                }
            }
        }
    }
    out
}

/// The wordings of a condition of the game or of a characteristic compared, after "if"; empty for any other.
pub(super) fn gn1js_state_texts(condition: &Condition) -> Vec<String> {
    let mut out = gn1js_phase_texts(condition);
    if let Condition::Compare { left, op, right } = condition {
        out.extend(gn1js_life_texts(left, *op, right));
        out.extend(gn1js_count_texts(left, *op, right));
        out.extend(gn1js_stat_texts(left, *op, right));
    }
    out
}
