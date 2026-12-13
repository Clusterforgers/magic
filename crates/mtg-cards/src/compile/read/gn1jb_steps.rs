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
fn gn1jb_opposite(first: &Condition, second: &Condition) -> bool {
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
                && gn1jb_negated(*op) == Some(*other_op)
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
fn gn1jb_negated(op: Cmp) -> Option<Cmp> {
    Some(match op {
        Cmp::Eq => Cmp::Ne,
        Cmp::Ne => Cmp::Eq,
        Cmp::Lt => Cmp::Ge,
        Cmp::Ge => Cmp::Lt,
        Cmp::Le => Cmp::Gt,
        Cmp::Gt => Cmp::Le,
    })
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
