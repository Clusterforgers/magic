//! Goal: a sentence is written only for the rules it means: "if C" right after a trigger's event is checked as it triggers and again on resolution (CR 603.4), "unless C" and "if C" of a step on resolution alone, and "it deals" is said of the source the event names, never of the card when another source dealt the damage.
use super::*;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).expect("an ability"))
}

/// The ability of the trigger with the step, the condition its own or the step's.
fn guarded(when: &str, condition: &str, step: &str, by_the_trigger: bool) -> String {
    if by_the_trigger {
        format!(r#"{{"Triggered":{{"when":{when},"if":{condition},"effects":[{step}]}}}}"#)
    } else {
        format!(
            r#"{{"Triggered":{{"when":{when},"effects":[{{"If":{{"condition":{condition},"then":[{step}]}}}}]}}}}"#
        )
    }
}

/// Whether some wording holds the words.
fn says(texts: &[String], words: &str) -> bool {
    texts.iter().any(|text| text.contains(words))
}

const ENTERS: &str = r#"{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#;
const UPKEEP: &str = r#"{"StepBegins":{"step":"Upkeep","whose":"You"}}"#;
const NO_SWAMP: &str = r#"{"Compare":{"left":{"Count":[{"Subtype":"Swamp"},{"ControlledBy":"You"}]},"op":"Eq","right":0}}"#;
const ARTIFACT: &str = r#"{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}"#;
const SACRIFICE: &str = r#"{"Sacrifice":{"filter":["This"]}}"#;
const DRAW: &str = r#"{"Draw":{}}"#;

#[rstest]
#[case::enters_no_swamp(ENTERS, NO_SWAMP, SACRIFICE)]
#[case::upkeep_no_swamp(UPKEEP, NO_SWAMP, SACRIFICE)]
#[case::upkeep_artifact(UPKEEP, ARTIFACT, DRAW)]
#[case::enters_artifact(ENTERS, ARTIFACT, DRAW)]
fn a_condition_after_the_event_is_the_triggers_own(
    #[case] when: &str,
    #[case] condition: &str,
    #[case] step: &str,
) {
    let own = wordings(&guarded(when, condition, step, true));
    assert!(says(&own, ", if "), "{own:#?}");
    assert!(!says(&own, " unless "), "{own:#?}");
    let late = wordings(&guarded(when, condition, step, false));
    assert_ne!(late, Vec::<String>::new());
    assert!(!says(&late, ", if "), "{late:#?}");
}

#[rstest]
#[case::enters(ENTERS, "When ~ enters, sacrifice it unless you control a Swamp.")]
#[case::upkeep(
    UPKEEP,
    "At the beginning of your upkeep, sacrifice ~ unless you control a Swamp."
)]
fn unless_is_asked_on_resolution(#[case] when: &str, #[case] printed: &str) {
    let late = wordings(&guarded(when, NO_SWAMP, SACRIFICE, false));
    assert!(late.iter().any(|text| text == printed), "{late:#?}");
}

/// An event that asks the condition itself makes the step's check the second one.
#[test]
fn a_condition_the_event_asks_too_is_said_after_it() {
    let quality = r#"{"SharesSubtype":"This"}"#;
    let condition = format!(
        r#"{{"CountOf":{{"subject":"Triggering","selector":[{quality}],"op":"Ge","right":1}}}}"#
    );
    let when = |more: &str| {
        format!(
            r#"{{"ZoneChange":{{"what":[{{"Type":"Creature"}},{{"ControlledBy":"You"}}{more}],"to":"Battlefield"}}}}"#
        )
    };
    let asked = wordings(&guarded(
        &when(&format!(",{quality}")),
        &condition,
        DRAW,
        false,
    ));
    let free = wordings(&guarded(&when(""), &condition, DRAW, false));
    assert!(!says(&free, ", if "), "{free:#?}");
    assert!(asked.len() >= free.len());
}

#[rstest]
#[case::creatures_you_control(r#"{"Type":"Creature"},{"ControlledBy":"You"}"#)]
#[case::your_dragons(r#"{"Subtype":"Dragon"},{"ControlledBy":"You"}"#)]
#[case::your_commanders(r#""Commander",{"ControlledBy":"You"}"#)]
fn it_deals_is_said_of_the_source_the_event_names(#[case] source: &str) {
    let ability = |by: &str| {
        wordings(&format!(
            r#"{{"Triggered":{{"when":{{"DealsDamage":{{"source":[{source}],"to":"Opponents","combat":true}}}},"effects":[{{"DealDamage":{{{by}"to":"Opponents","amount":"Triggering"}}}}]}}}}"#
        ))
    };
    for by in ["", r#""source":"This","#] {
        let own = ability(by);
        assert!(!says(&own, ", it deals "), "{own:#?}");
    }
}
