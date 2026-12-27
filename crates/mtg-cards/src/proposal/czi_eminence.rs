//! czi: eminence, one sentence of the card that two abilities play: "..., if ~ is in the command zone or on the
//! battlefield, ..." is a trigger from the battlefield and the same trigger from the command zone.

use serde_json::{Value, json};

use crate::ability::Ability;

/// What the sentence says of where the card is.
const WHERE: &str = ", if ~ is in the command zone or on the battlefield,";

/// The trigger alone, when the two are the same one, `field` from the battlefield and `command` from the command zone.
pub(super) fn from_both(field: &Ability, command: &Ability) -> Option<Ability> {
    let mut whole: Value = serde_json::to_value(field).ok()?;
    let mut other: Value = serde_json::to_value(command).ok()?;
    let trigger = whole.get_mut("Triggered")?.as_object_mut()?;
    let from = other.get_mut("Triggered")?.as_object_mut()?.remove("from");
    let here = json!({ "Compare": { "left": { "Count": ["This"] }, "op": "Ge", "right": 1 } });
    // The trigger from the battlefield says itself that its card must still be there; the engine asks it of the other one.
    if trigger.remove("if") != Some(here) {
        return None;
    }
    if from != Some(json!("Command")) || whole != other {
        return None;
    }
    serde_json::from_value(whole).ok()
}

/// The sentence without where the card is, when it says so once.
pub(super) fn anywhere(text: &str) -> Option<String> {
    let (before, after) = text.split_once(WHERE)?;
    (!before.contains(". ") && !after.contains(WHERE)).then(|| format!("{before},{after}"))
}

#[cfg(test)]
mod tests {
    //! Goal: the sentence of an eminence trigger is two triggers that differ in their zone alone; another zone, condition,
    //! event or effect of one of them, or none that its card is still in play, is no such pair, and other words for where
    //! the card is are none of its sentence.
    use rstest::rstest;

    use super::{anywhere, from_both};
    use crate::ability::Ability;

    const HERE: &str = r#","if":{"Compare":{"left":{"Count":["This"]},"op":"Ge","right":1}}"#;
    const THERE: &str = r#","from":"Command""#;

    fn upkeep(draws: usize, more: &str) -> Ability {
        let when = r#""when":{"StepBegins":{"step":"Upkeep","whose":"You"}}"#;
        let text = format!(
            r#"{{"Triggered":{{{when}{more},"effects":[{{"Draw":{{"count":{draws}}}}}]}}}}"#
        );
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}"))
    }

    #[rstest]
    #[case::not_asked_again(upkeep(2, ""), upkeep(2, THERE), false)]
    #[case::still_there(upkeep(2, HERE), upkeep(2, THERE), true)]
    #[case::the_same_zone(upkeep(2, ""), upkeep(2, ""), false)]
    #[case::twice_from_command(upkeep(2, THERE), upkeep(2, THERE), false)]
    #[case::the_other_order(upkeep(2, THERE), upkeep(2, ""), false)]
    #[case::from_a_graveyard(upkeep(2, HERE), upkeep(2, r#","from":"Graveyard""#), false)]
    #[case::another_number(upkeep(2, HERE), upkeep(3, THERE), false)]
    #[case::another_condition(upkeep(2, r#","if":"YourTurn""#), upkeep(2, THERE), false)]
    fn two_triggers_of_one_sentence(
        #[case] field: Ability,
        #[case] command: Ability,
        #[case] one: bool,
    ) {
        assert_eq!(from_both(&field, &command).is_some(), one);
        assert!(from_both(&field, &command).is_none_or(|whole| whole == upkeep(2, "")));
    }

    #[rstest]
    #[case::said(
        "At the beginning of your upkeep, if ~ is in the command zone or on the battlefield, draw a card.",
        Some("At the beginning of your upkeep, draw a card.")
    )]
    #[case::command_only(
        "At the beginning of your upkeep, if ~ is in the command zone, draw a card.",
        None
    )]
    #[case::and_for_or(
        "At the beginning of your upkeep, if ~ is in the command zone and on the battlefield, draw a card.",
        None
    )]
    #[case::unsaid("At the beginning of your upkeep, draw a card.", None)]
    #[case::of_a_later_sentence(
        "At the beginning of your upkeep, draw a card. Then, if ~ is in the command zone or on the battlefield, draw a card.",
        None
    )]
    fn where_the_card_is(#[case] text: &str, #[case] rest: Option<&str>) {
        assert_eq!(anywhere(text).as_deref(), rest);
    }
}
