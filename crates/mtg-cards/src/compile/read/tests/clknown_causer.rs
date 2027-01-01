//! Goal: "a player puts X onto the battlefield, that player ..." is written for the player who put the permanent there
//! alone (`R115Causer`), and never for the controller of the permanent, who may be another player.
use super::*;

/// Whether a trigger for a permanent of the kind `what` that asks `who` is written as `text`.
fn says(what: &str, who: &str, effects: &str, text: &str) -> bool {
    let rules = format!(
        r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":[{what}],"to":"Battlefield"}}}},"effects":{}}}}}"#,
        effects.replace("WHO", who)
    );
    clx_says(&ability(&rules), text)
}

const RETURN: &str = r#"[{"Choose":{"who":WHO,"from":{"Each":[{"Type":"Land"},{"ControlledBy":WHO}]},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":"Hand"}}]"#;
const BLIGHT: &str = r#"[{"Pay":{"who":WHO,"cost":[{"Blight":1}],"unpaid":[{"DealDamage":{"to":WHO,"amount":3}}]}}]"#;

#[rstest]
#[case::a_land_returned(
    r#"{"Type":"Creature"},{"Not":"Token"}"#,
    RETURN,
    "Whenever a player puts a nontoken creature onto the battlefield, that player returns a land they control to its owner's hand."
)]
#[case::damage_unless(
    r#"{"Subtype":"Swamp"}"#,
    BLIGHT,
    "Whenever a player puts a Swamp onto the battlefield, ~ deals 3 damage to that player unless the player puts a -1/-1 counter on a creature they control."
)]
fn the_player_who_put_it_there_is_the_one_meant(
    #[case] what: &str,
    #[case] effects: &str,
    #[case] text: &str,
) {
    assert!(says(what, r#""R115Causer""#, effects, text));
    for other in [r#"{"ControllerOf":"Triggering"}"#, r#""You""#] {
        assert!(!says(what, other, effects, text), "accepted: {other}");
    }
}
