//! gn1js3: the two abilities of a Case (CR 719) as it prints them: "To solve — <condition>" for the trigger at its
//! controller's end step that solves it while unsolved (CR 719.4), and "Solved — <ability>" for an ability that works
//! only while it is solved (CR 719.3c), its words those of the ability without that condition.

use crate::compile::read::ability_json::{ability_of, value_of};
use crate::compile::read::distinct::Distinct as _;
use serde_json::{Value, json};

use super::render::capitalize;
use crate::ability::Ability;
use crate::refs::{Pred, Ref, Selector};
use crate::value::{Amount, Cmp, Condition, StatKind};

/// The most wordings one solved ability adds.
const GN1JS3_MOST: usize = 512;

/// The words of a Case's two labels.
const SOLVED: &str = "Solved \u{2014} ";
/// The label of the solving trigger.
const TO_SOLVE: &str = "To solve \u{2014} ";

/// Whether the condition says the card is solved: a match of `Solved` or a count of the card with it.
fn gn1js3_solved(condition: &Value) -> bool {
    *condition == json!({ "Matches": { "subject": "This", "selector": ["Solved"] } })
        || *condition
            == json!({ "Compare": { "left": { "Count": ["This", "Solved"] }, "op": "Ge", "right": 1 } })
}

/// Whether the condition says the card is not solved, in either shape.
fn gn1js3_unsolved(condition: &Value) -> bool {
    *condition == json!({ "Not": { "Matches": { "subject": "This", "selector": ["Solved"] } } })
        || *condition
            == json!({ "Compare": { "left": { "Count": ["This", { "Not": "Solved" }] }, "op": "Ge", "right": 1 } })
}

/// The condition left when the card's own solved state is taken out of it: `Value::Null` for the state alone, the
/// other part of an `All` of two.
fn gn1js3_without(condition: &Value, state: fn(&Value) -> bool) -> Option<Value> {
    if state(condition) {
        return Some(Value::Null);
    }
    let parts = condition.get("All")?.as_array()?;
    let [first, second] = parts.as_slice() else {
        return None;
    };
    if state(first) {
        Some(second.clone())
    } else if state(second) {
        Some(first.clone())
    } else {
        None
    }
}

/// The condition as an intervening "if" says it, from the words a stand-in trigger at the same moment gives it.
fn gn1js3_condition_texts(condition: &Value, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    const HEAD: &str = "At the beginning of your end step, if ";
    let stand_in = json!({ "Triggered": {
        "when": { "StepBegins": { "step": "End", "whose": "You" } },
        "if": condition,
        "effects": [{ "Draw": {} }]
    } });
    let Ok(stand_in) = serde_json::from_value::<Ability>(stand_in) else {
        return Vec::new();
    };
    let mut texts: Vec<String> = Vec::new();
    for text in written(&stand_in) {
        let said = text
            .strip_prefix(HEAD)
            .and_then(|rest| rest.strip_suffix(", draw a card."));
        if let Some(said) = said
            && !texts.iter().any(|known| known == said)
        {
            texts.push(said.to_owned());
        }
    }
    let more: Vec<String> = texts
        .iter()
        .filter_map(|said| gn1js3_your_turn_said(said))
        .collect();
    texts.add_new(more);
    texts
}

/// A condition checked in your end step as the Cases also say it: "you've gained 5 or more life this turn" for "you
/// gained ...", and "3 or more creatures attacked this turn" for "you attacked with 3 or more creatures this turn", as
/// only the active player attacks (CR 508.1a).
fn gn1js3_your_turn_said(said: &str) -> Option<String> {
    if let Some(group) = said
        .strip_prefix("you attacked with ")
        .and_then(|rest| rest.strip_suffix(" this turn"))
    {
        return Some(format!("{group} attacked this turn"));
    }
    let (verb, rest) = said.strip_prefix("you ")?.split_once(' ')?;
    verb.ends_with("ed")
        .then(|| format!("you've {verb} {rest}"))
}

/// "there are five colors among permanents you control": the colors among your permanents counted against a number.
pub(super) fn gn1js3_colors_texts(condition: &Condition) -> Vec<String> {
    let Condition::Compare {
        left: Amount::Distinct {
            of,
            stat: StatKind::Colors,
        },
        op: Cmp::Ge,
        right: Amount::Fixed(number),
    } = condition
    else {
        return Vec::new();
    };
    if *of != Selector(vec![Pred::ControlledBy(Ref::You)]) {
        return Vec::new();
    }
    let Ok(number) = u32::try_from(*number) else {
        return Vec::new();
    };
    let mut texts: Vec<String> = super::facts::quantity_texts(number)
        .iter()
        .filter(|_| number > 1)
        .map(|n| format!("there are {n} or more colors among permanents you control"))
        .collect();
    // No permanent has more than the five colors, so five or more is all five.
    if number == 5 {
        texts.push("there are five colors among permanents you control".to_owned());
    }
    texts
}

/// Adds the wordings of a Case's abilities: the solving trigger as "To solve — <condition>" and an ability that works
/// only while the Case is solved as "Solved — " before the words of the ability without that condition.
pub(super) fn gn1js3_case_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Some(value) = value_of(ability) else {
        return;
    };
    let mut more = Vec::new();
    if let Some(body) = value.get("Triggered")
        && body.get("when") == Some(&json!({ "StepBegins": { "step": "End", "whose": "You" } }))
        && body.get("effects") == Some(&json!([{ "Solve": { "what": "This" } }]))
        && body.get("targets").is_none()
        && let Some(condition) = body
            .get("if")
            .and_then(|condition| gn1js3_without(condition, gn1js3_unsolved))
        && !condition.is_null()
    {
        let mut said = gn1js3_condition_texts(&condition, written);
        if let Ok(typed) = serde_json::from_value::<Condition>(condition) {
            said.extend(gn1js3_colors_texts(&typed));
        }
        more.extend(
            said.iter()
                .map(|text| format!("{TO_SOLVE}{}", capitalize(text))),
        );
    }
    for (head, key) in [
        ("Triggered", "if"),
        ("Activated", "condition"),
        ("Static", "condition"),
    ] {
        let Some(condition) = value.get(head).and_then(|body| body.get(key)) else {
            continue;
        };
        let Some(left) = gn1js3_without(condition, gn1js3_solved) else {
            continue;
        };
        let mut unsolved = value.clone();
        let Some(body) = unsolved.get_mut(head).and_then(Value::as_object_mut) else {
            continue;
        };
        if left.is_null() {
            body.remove(key);
        } else {
            body.insert(key.to_owned(), left);
        }
        let Ok(unsolved) = ability_of(&unsolved) else {
            continue;
        };
        more.extend(
            written(&unsolved)
                .into_iter()
                .take(GN1JS3_MOST)
                .map(|text| format!("{SOLVED}{text}")),
        );
    }
    super::gn1js3_named::gn1js3_add(texts, &more);
}
