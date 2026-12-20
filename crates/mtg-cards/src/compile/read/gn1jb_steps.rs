//! gn1jb conditional last steps of the composition: "Untap it. If it's a Bear, put a +1/+1 counter on it.", "Put a
//! loyalty counter on it if it's a planeswalker.", "Then if that creature is a Turtle, ..." and two steps under
//! opposite conditions as one step replaced: "Return target permanent to its owner's hand. If that permanent is red or
//! green, put it on top of its owner's library instead."

use crate::effect::Effect;
use crate::refs::{Ref, Selector};
use crate::value::{Amount, Cmp, Condition};

/// The most wordings of a conditional last step taken.
const GN1JB_LAST: usize = 12;

/// Whether two conditions are each other's opposite: exactly one of them holds.
pub(super) fn gn1jb_opposite(first: &Condition, second: &Condition) -> bool {
    // One object of a kind in any shape, held in one and not in the other (gn1js).
    if let (Some((subject, kind, held)), Some((other, other_kind, other_held))) = (
        super::gn1js_objects::gn1js_one(first),
        super::gn1js_objects::gn1js_one(second),
    ) && subject == other
        && gn1jb_same_selector(&kind, &other_kind)
        && held != other_held
    {
        return true;
    }
    match (first, second) {
        (Condition::Not(inner), other) | (other, Condition::Not(inner)) => **inner == *other,
        (
            Condition::Compare { left, op, right },
            Condition::Compare {
                left: other_left,
                op: other_op,
                right: other_right,
            },
        ) => {
            gn1jb_same_amount(left, other_left)
                && gn1jb_same_amount(right, other_right)
                && gn1jb_negated(*op) == *other_op
        }
        (Condition::CountOf { .. }, Condition::CountOf { .. }) => {
            match (gn1jb_kind(first), gn1jb_kind(second)) {
                (Some((subject, kind, held)), Some((other, other_kind, other_held))) => {
                    subject == other && gn1jb_same_selector(kind, other_kind) && held != other_held
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// The comparison that holds exactly when `op` does not.
fn gn1jb_negated(op: Cmp) -> Cmp {
    match op {
        Cmp::Eq => Cmp::Ne,
        Cmp::Ne => Cmp::Eq,
        Cmp::Lt => Cmp::Ge,
        Cmp::Ge => Cmp::Lt,
        Cmp::Le => Cmp::Gt,
        Cmp::Gt => Cmp::Le,
    }
}

/// Two amounts that count the same: a count's predicates in any order.
fn gn1jb_same_amount(first: &Amount, second: &Amount) -> bool {
    match (first, second) {
        (Amount::Count(first), Amount::Count(second)) => gn1jb_same_selector(first, second),
        _ => first == second,
    }
}

/// Two selectors of the same predicates in any order.
fn gn1jb_same_selector(first: &Selector, second: &Selector) -> bool {
    first.0.len() == second.0.len() && first.0.iter().all(|pred| second.0.contains(pred))
}

/// The one object counted, its kind and whether it is of it, for a count of one object at one (or more) or none.
fn gn1jb_kind(condition: &Condition) -> Option<(&Ref, &Selector, bool)> {
    let Condition::CountOf {
        subject,
        selector,
        op,
        right: Amount::Fixed(number),
    } = condition
    else {
        return None;
    };
    let held = match (op, number) {
        (Cmp::Ge | Cmp::Eq, 1) | (Cmp::Gt, 0) => true,
        (Cmp::Eq | Cmp::Le, 0) | (Cmp::Lt, 1) => false,
        _ => return None,
    };
    matches!(subject, Ref::Target(0) | Ref::This).then_some((subject, selector, held))
}

/// The steps before the last with a step under the opposite condition said plainly, when the last step replaces it
/// ("... instead"); none otherwise.
pub(super) fn gn1jb_replaced(before: &[Effect], last: &Effect) -> Option<Vec<Effect>> {
    let (
        Some(Effect::If {
            condition: first,
            then,
            otherwise: first_otherwise,
        }),
        Effect::If {
            condition: second,
            otherwise: second_otherwise,
            ..
        },
    ) = (before.last(), last)
    else {
        return None;
    };
    if !first_otherwise.is_empty() || !second_otherwise.is_empty() || !gn1jb_opposite(first, second)
    {
        return None;
    }
    let mut steps = before[..before.len() - 1].to_vec();
    steps.extend(then.iter().cloned());
    Some(steps)
}

/// The wordings of a step that replaces the one before: "If C, S instead.", "If C, instead S." and "S instead if C.".
pub(super) fn gn1jb_instead(wordings: &[String]) -> Vec<String> {
    wordings
        .iter()
        .flat_map(|text| {
            if let Some(rest) = text.strip_prefix("If ")
                && let Some((condition, sentence)) = rest.split_once(", ")
                && let Some(sentence) = sentence.strip_suffix('.')
            {
                return vec![
                    format!("If {condition}, {sentence} instead."),
                    format!("If {condition}, instead {sentence}."),
                ];
            }
            text.rsplit_once(" if ")
                .map(|(sentence, condition)| format!("{sentence} instead if {condition}"))
                .into_iter()
                .collect()
        })
        .collect()
}

/// The wordings of a conditional last step, the present tense first ("If it's a creature", not "If it was a creature"):
/// an earlier step left the target where it is; "a creature card" only of a target card (`cards`).
pub(super) fn gn1jb_conditional(wordings: Vec<String>, cards: bool) -> Vec<String> {
    // A permanent is not "a creature card".
    let wordings = wordings
        .into_iter()
        .filter(|text| cards || !gn1jb_card_kind(text));
    // The Oracle says "it's a creature", not "it is a creature".
    let wordings =
        wordings.filter(|text| !text.contains("If it is ") && !text.contains(" if it is "));
    let past = |text: &String| {
        [" was ", " wasn't ", " had "]
            .iter()
            .any(|word| text.contains(word))
    };
    let (mut present, earlier): (Vec<String>, Vec<String>) = wordings.partition(|text| !past(text));
    present.extend(earlier);
    present.truncate(GN1JB_LAST);
    present
}

/// "Then if that creature is a Turtle, ...": the conditional last sentence opened by "Then".
pub(super) fn gn1jb_then(sentences: &[String]) -> Vec<String> {
    sentences
        .iter()
        .map(|sentence| {
            format!(
                "Then {}",
                super::r5516_reflexive::r5516_lower_first(sentence)
            )
        })
        .collect()
}

/// The colors of the color wheel, in its order.
const GN1JB_COLORS: [&str; 5] = ["white", "blue", "black", "red", "green"];

/// "red or green" for the kind "green or red permanent" or "red or green card": its colors alone, in the order of the
/// color wheel; none for a kind that is more than colors.
pub(super) fn gn1jb_colors(phrase: &str) -> Option<String> {
    let colors = phrase
        .strip_suffix(" permanent")
        .or_else(|| phrase.strip_suffix(" card"))
        .unwrap_or(phrase);
    let mut found: Vec<usize> = colors
        .split([',', ' '])
        .filter(|word| !word.is_empty() && *word != "or")
        .map(|word| GN1JB_COLORS.iter().position(|color| *color == word))
        .collect::<Option<_>>()?;
    found.sort_unstable();
    found.dedup();
    let names: Vec<&str> = found.iter().map(|at| GN1JB_COLORS[*at]).collect();
    Some(match names.as_slice() {
        [] => return None,
        [one] => (*one).to_owned(),
        [first, second] => format!("{first} or {second}"),
        [rest @ .., last] => format!("{}, or {last}", rest.join(", ")),
    })
}

/// The kind said with its own verb: "an opponent controls that creature" for "creature an opponent controls", "it isn't
/// a creature" for "noncreature permanent".
pub(super) fn gn1jb_kind_forms(phrase: &str, subjects: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for subject in subjects.iter().filter(|subject| *subject != "~") {
        for (ending, controls) in [
            (" an opponent controls", "an opponent controls"),
            (" you control", "you control"),
            (" you don't control", "you don't control"),
        ] {
            if phrase
                .strip_suffix(ending)
                .is_some_and(|noun| !noun.contains(' '))
            {
                out.push(format!("{controls} {subject}"));
            }
        }
        if let Some(noun) = phrase
            .strip_suffix(" permanent")
            .and_then(|kind| kind.strip_prefix("non"))
            .filter(|noun| !noun.contains(' '))
        {
            let article = super::triggers::article(noun);
            out.push(format!("{subject} isn't {article} {noun}"));
        }
    }
    out
}

/// Whether the wording says of its subject that it "is a ... card".
fn gn1jb_card_kind(text: &str) -> bool {
    ["is a", "is an", "'s a", "'s an"].iter().any(|verb| {
        text.match_indices(&format!("{verb} ")).any(|(at, _)| {
            let rest = &text[at + verb.len()..];
            let end = rest.find([',', '.']).unwrap_or(rest.len());
            rest[..end].ends_with(" card")
        })
    })
}

/// "black or red" for one color or a choice of colors, in the order of the color wheel.
pub(super) fn gn1jb_color_phrase(selector: &Selector) -> Option<String> {
    let colors: Vec<&crate::refs::Pred> = match selector.0.as_slice() {
        [crate::refs::Pred::AnyOf(any)] => any.iter().collect(),
        [one] => vec![one],
        _ => return None,
    };
    let names: Vec<String> = colors
        .iter()
        .map(|pred| match pred {
            crate::refs::Pred::Color(color) => Some(format!("{color:?}").to_lowercase()),
            _ => None,
        })
        .collect::<Option<_>>()?;
    gn1jb_colors(&names.join(" or "))
}

/// The effects that move a card between zones or tap or untap one: a step of them can change what a later condition
/// counts or sees.
const GN1JB_CHANGES: [&str; 9] = [
    "\"Move\"",
    "\"Destroy\"",
    "\"Exile\"",
    "\"Sacrifice\"",
    "\"Discard\"",
    "\"Mill\"",
    "\"Draw\"",
    "\"Tap\"",
    "\"Untap\"",
];

/// Whether the steps leave the condition as it was: none of them moves a card or taps one when the condition counts
/// cards or asks whether something is tapped.
pub(super) fn gn1jb_keeps(condition: &Condition, steps: &[Effect]) -> bool {
    let (Ok(condition), Ok(steps)) = (
        serde_json::to_string(condition),
        serde_json::to_string(steps),
    ) else {
        return false;
    };
    let watched = ["\"In\"", "Tapped", "Count", "Hand", "Graveyard", "Library"]
        .iter()
        .any(|word| condition.contains(word));
    !watched || !GN1JB_CHANGES.iter().any(|effect| steps.contains(effect))
}

/// The steps with the last two, under opposite conditions, as one step and its other branch, each condition first:
/// "If it's tapped, put a stun counter on it. Otherwise, tap it." and "... deals 3 damage instead if ...". None when the
/// earlier step could change what the later condition sees.
pub(super) fn gn1jb_merged(before: &[Effect], last: &Effect) -> Vec<Vec<Effect>> {
    let (
        Some(Effect::If {
            condition: first,
            then: first_then,
            otherwise: first_otherwise,
        }),
        Effect::If {
            condition: second,
            then: second_then,
            otherwise: second_otherwise,
        },
    ) = (before.last(), last)
    else {
        return Vec::new();
    };
    if !first_otherwise.is_empty()
        || !second_otherwise.is_empty()
        || !(gn1jb_opposite(first, second) || gn1jb_tapped_pair(first, second))
        || !gn1jb_keeps(second, first_then)
    {
        return Vec::new();
    }
    let head = &before[..before.len() - 1];
    [
        (first, first_then, second_then),
        (second, second_then, first_then),
    ]
    .into_iter()
    .map(|(condition, then, otherwise)| {
        let mut steps = head.to_vec();
        steps.push(Effect::If {
            condition: condition.clone(),
            then: then.clone(),
            otherwise: otherwise.clone(),
        });
        steps
    })
    .collect()
}

/// Two kinds alike but for one being tapped where the other is untapped: an object is exactly one of them.
fn gn1jb_tapped_or_not(first: &Selector, second: &Selector) -> bool {
    use crate::refs::Pred;
    let flipped: Vec<Pred> = first
        .0
        .iter()
        .map(|pred| match pred {
            Pred::Tapped => Pred::Untapped,
            Pred::Untapped => Pred::Tapped,
            other => other.clone(),
        })
        .collect();
    flipped != first.0 && gn1jb_same_selector(&Selector(flipped), second)
}

/// The last step with its one destruction under a condition able to be regenerated, and whether it was not: "instead
/// destroy that creature. It can't be regenerated." says the rider after the step.
pub(super) fn gn1jb_unregenerated(last: &Effect) -> (Effect, bool) {
    if let Effect::If {
        condition,
        then,
        otherwise,
    } = last
        && otherwise.is_empty()
        && let [
            Effect::Destroy {
                what,
                regenerate: false,
                bind: None,
            },
        ] = then.as_slice()
    {
        let then = vec![Effect::Destroy {
            what: what.clone(),
            regenerate: true,
            bind: None,
        }];
        return (
            Effect::If {
                condition: condition.clone(),
                then,
                otherwise: Vec::new(),
            },
            true,
        );
    }
    (last.clone(), false)
}

/// Adds the wordings of the ability with its last two steps under opposite conditions as one step and its other
/// branch, which the writers of "Otherwise" and "instead" word.
pub(super) fn gn1jb_merged_wordings(
    ability: &crate::ability::Ability,
    (before, last): (&[Effect], &Effect),
    written: fn(&crate::ability::Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    for steps in gn1jb_merged(before, last) {
        let Some(merged) = super::r5516_reflexive::r5516_with_steps(ability, &steps) else {
            continue;
        };
        for text in written(&merged) {
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
}

/// Whether the one object is of a kind in one condition and of the same kind but tapped where the other says
/// untapped: "If it's tapped, ... Otherwise, ...".
fn gn1jb_tapped_pair(first: &Condition, second: &Condition) -> bool {
    match (gn1jb_kind(first), gn1jb_kind(second)) {
        (Some((subject, kind, true)), Some((other, other_kind, true))) => {
            subject == other && gn1jb_tapped_or_not(kind, other_kind)
        }
        _ => false,
    }
}

/// The rider of a destruction that can't be regenerated after each wording of the last step.
pub(super) fn gn1jb_add_rider(lasts: &mut [String], rider: bool) {
    if rider {
        for text in lasts {
            text.push_str(" It can't be regenerated.");
        }
    }
}
