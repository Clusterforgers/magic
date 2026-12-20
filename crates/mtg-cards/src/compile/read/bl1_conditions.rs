//! Conditions the drafts spell as a comparison of a number a condition picks (bl1): "the number is 1 if C, else 0, and
//! it is at least 1" is C, "... and it is 0" is not C, and a number on one side only is C or (not C and) the other
//! comparison. The plain condition is what the card prints ("if you weren't the starting player", "if you have the
//! city's blessing"), with the wordings no other writer gives: the starting player (CR 103.1), "tribute wasn't paid"
//! (CR 702.104b) and the void condition ("a nonland permanent left the battlefield this turn or a spell was warped this
//! turn").

use serde_json::{Map, Value, json};

use crate::ability::Ability;
use crate::refs::Ref;
use crate::value::{Amount, Cmp, Condition};

/// The words of a condition no other condition writer words, after "if".
pub(super) fn bl1_condition_text(condition: &Condition) -> Option<String> {
    match condition {
        Condition::StartingPlayer(Ref::You) => Some("you were the starting player".to_owned()),
        Condition::Not(inner) if **inner == Condition::StartingPlayer(Ref::You) => {
            Some("you weren't the starting player".to_owned())
        }
        // The permanent remembers 1 for a paid tribute and 0 for none (CR 702.104b).
        Condition::Compare {
            left: Amount::Chosen,
            op: Cmp::Eq,
            right: Amount::Fixed(0),
        } => Some("tribute wasn't paid".to_owned()),
        _ => void(condition).then(|| {
            "a nonland permanent left the battlefield this turn or a spell was warped this turn"
                .to_owned()
        }),
    }
}

/// Whether the condition is the one of void: a nonland permanent left the battlefield or a spell was warped this turn.
fn void(condition: &Condition) -> bool {
    let tallied = |what: &str| json!({ "Compare": { "left": { "Tallied": { "who": "EachPlayer", "what": what } }, "op": "Ge", "right": 1 } });
    serde_json::to_value(condition).is_ok_and(|value| {
        value == json!({ "Any": [tallied("NonlandPermanentsLeft"), tallied("SpellsWarped")] })
    })
}

/// Whether `left op right` holds for two numbers.
fn holds(left: i64, op: &str, right: i64) -> Option<bool> {
    Some(match op {
        "Eq" => left == right,
        "Ne" => left != right,
        "Lt" => left < right,
        "Le" => left <= right,
        "Gt" => left > right,
        "Ge" => left >= right,
        _ => return None,
    })
}

/// The comparison of a number a condition picks as the condition itself; `None` for any other value.
fn plain_compare(compare: &Map<String, Value>) -> Option<Value> {
    let when = compare.get("left")?.get("When")?;
    let (condition, then, otherwise) = (
        when.get("condition")?,
        when.get("then")?,
        when.get("otherwise")?,
    );
    let op = compare.get("op")?.as_str()?;
    let right = compare.get("right")?;
    let bound = right.as_i64()?;
    let not = || json!({ "Not": condition.clone() });
    let other = |side: &Value| json!({ "Compare": { "left": side.clone(), "op": op, "right": right.clone() } });
    let side = |value: &Value| value.as_i64().and_then(|number| holds(number, op, bound));
    Some(match (side(then), side(otherwise)) {
        (Some(true), Some(false)) => condition.clone(),
        (Some(false), Some(true)) => not(),
        (Some(true), None) => json!({ "Any": [condition.clone(), other(otherwise)] }),
        (Some(false), None) => json!({ "All": [not(), other(otherwise)] }),
        (None, Some(true)) => json!({ "Any": [not(), other(then)] }),
        (None, Some(false)) => json!({ "All": [condition.clone(), other(then)] }),
        _ => return None,
    })
}

/// The value with each comparison of a picked number written as its condition, and a double "not" dropped; whether
/// anything changed.
fn plain(value: &mut Value) -> bool {
    let mut changed = false;
    match value {
        Value::Array(items) => {
            for item in items {
                changed |= plain(item);
            }
        }
        Value::Object(fields) => {
            for field in fields.values_mut() {
                changed |= plain(field);
            }
        }
        _ => {}
    }
    loop {
        let replaced = match value {
            Value::Object(fields) if fields.len() == 1 => {
                if let Some(Value::Object(compare)) = fields.get("Compare") {
                    plain_compare(compare)
                } else if let Some(Value::Object(inner)) = fields.get("Not")
                    && inner.len() == 1
                    && let Some(twice) = inner.get("Not")
                {
                    Some(twice.clone())
                } else {
                    None
                }
            }
            _ => None,
        };
        let Some(replaced) = replaced else {
            return changed;
        };
        *value = replaced;
        changed = true;
    }
}

/// The wordings of the ability with its picked-number comparisons written as their conditions.
pub(super) fn bl1_plain_condition_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Ok(mut value) = serde_json::to_value(ability) else {
        return;
    };
    if !plain(&mut value) {
        return;
    }
    let Ok(plain_ability) = serde_json::from_value::<Ability>(value) else {
        return;
    };
    for wording in written(&plain_ability) {
        if !texts.contains(&wording) {
            texts.push(wording);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a comparison of a number a condition picks becomes the condition, its negation, or the condition with the
    //! other comparison for each operator and side, a double "not" goes, and a comparison of plain numbers stays.
    use rstest::rstest;

    use super::*;

    const C: &str = r#"{"CitysBlessing":"You"}"#;

    fn compare(then: &str, otherwise: &str, op: &str, right: i64) -> Value {
        let condition: Value = serde_json::from_str(C).unwrap_or_default();
        let then: Value = serde_json::from_str(then).unwrap_or_default();
        let otherwise: Value = serde_json::from_str(otherwise).unwrap_or_default();
        json!({ "Compare": { "left": { "When": { "condition": condition, "then": then, "otherwise": otherwise } }, "op": op, "right": right } })
    }

    fn condition() -> Value {
        serde_json::from_str(C).unwrap_or_default()
    }

    fn count() -> Value {
        json!({ "Count": [{ "Type": "Creature" }] })
    }

    #[rstest]
    #[case::at_least_one(compare("1", "0", "Ge", 1), condition())]
    #[case::equal_one(compare("1", "0", "Eq", 1), condition())]
    #[case::equal_zero(compare("1", "0", "Eq", 0), json!({ "Not": condition() }))]
    #[case::swapped(compare("0", "1", "Ge", 1), json!({ "Not": condition() }))]
    #[case::greater_than_zero(compare("1", "0", "Gt", 0), condition())]
    #[case::less_than_one(compare("1", "0", "Lt", 1), json!({ "Not": condition() }))]
    #[case::then_a_number_that_holds(
        compare("20", r#"{"Count":[{"Type":"Creature"}]}"#, "Ge", 20),
        json!({ "Any": [condition(), { "Compare": { "left": count(), "op": "Ge", "right": 20 } }] })
    )]
    #[case::then_a_number_that_fails(
        compare("0", r#"{"Count":[{"Type":"Creature"}]}"#, "Ge", 20),
        json!({ "All": [{ "Not": condition() }, { "Compare": { "left": count(), "op": "Ge", "right": 20 } }] })
    )]
    #[case::otherwise_a_number_that_holds(
        compare(r#"{"Count":[{"Type":"Creature"}]}"#, "20", "Ge", 20),
        json!({ "Any": [{ "Not": condition() }, { "Compare": { "left": count(), "op": "Ge", "right": 20 } }] })
    )]
    #[case::otherwise_a_number_that_fails(
        compare(r#"{"Count":[{"Type":"Creature"}]}"#, "0", "Ge", 20),
        json!({ "All": [condition(), { "Compare": { "left": count(), "op": "Ge", "right": 20 } }] })
    )]
    #[case::not_of_a_negation(json!({ "Not": compare("0", "1", "Ge", 1) }), condition())]
    fn a_picked_number_compared_is_its_condition(
        #[case] mut value: Value,
        #[case] expected: Value,
    ) {
        assert!(plain(&mut value));
        assert_eq!(value, expected);
    }

    #[rstest]
    #[case::both_sides_hold(compare("1", "2", "Ge", 1))]
    #[case::both_sides_fail(compare("0", "0", "Ge", 1))]
    #[case::neither_side_a_number(compare(r#"{"Count":[]}"#, r#"{"Count":[]}"#, "Ge", 1))]
    #[case::plain_numbers(json!({ "Compare": { "left": count(), "op": "Ge", "right": 1 } }))]
    #[case::a_single_not(json!({ "Not": condition() }))]
    fn another_comparison_stays(#[case] mut value: Value) {
        let before = value.clone();
        assert!(!plain(&mut value));
        assert_eq!(value, before);
    }

    #[rstest]
    #[case::starting_player(r#"{"StartingPlayer":"You"}"#, Some("you were the starting player"))]
    #[case::not_starting_player(
        r#"{"Not":{"StartingPlayer":"You"}}"#,
        Some("you weren't the starting player")
    )]
    #[case::tribute(
        r#"{"Compare":{"left":"Chosen","op":"Eq","right":0}}"#,
        Some("tribute wasn't paid")
    )]
    #[case::void(
        r#"{"Any":[{"Compare":{"left":{"Tallied":{"who":"EachPlayer","what":"NonlandPermanentsLeft"}},"op":"Ge","right":1}},{"Compare":{"left":{"Tallied":{"who":"EachPlayer","what":"SpellsWarped"}},"op":"Ge","right":1}}]}"#,
        Some("a nonland permanent left the battlefield this turn or a spell was warped this turn")
    )]
    #[case::an_opponent_started(r#"{"StartingPlayer":"Opponents"}"#, None)]
    #[case::chosen_one(r#"{"Compare":{"left":"Chosen","op":"Eq","right":1}}"#, None)]
    #[case::void_half(
        r#"{"Any":[{"Compare":{"left":{"Tallied":{"who":"EachPlayer","what":"NonlandPermanentsLeft"}},"op":"Ge","right":1}}]}"#,
        None
    )]
    fn a_condition_has_its_printed_words(#[case] json: &str, #[case] expected: Option<&str>) {
        let condition: Condition = serde_json::from_str(json).unwrap();
        assert_eq!(bl1_condition_text(&condition).as_deref(), expected);
    }
}
