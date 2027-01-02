//! Goal: modes an opponent chooses are written under "an opponent chooses one", with "that player" for who chose and "you"
//! for the controller, whatever the modes do; another chooser, number of modes or player in the clause or in the data is
//! refused.
use rstest::rstest;

use super::*;

/// A spell whose modes the player chooses, with the steps of each.
fn modal(who: &str, modes: &[&str]) -> String {
    let modes: Vec<String> = (modes.iter())
        .map(|steps| format!(r#"{{"effects":[{steps}]}}"#))
        .collect();
    format!(
        r#"{{"Spell":{{"effects":[{{"Modal":{{{who}"modes":[{}]}}}}]}}}}"#,
        modes.join(",")
    )
}

const OPPONENT: &str = r#""who":"Opponents","#;
const DRAW: &str = r#"{"Draw":{"count":3}}"#;
const LIFE: &str = r#"{"GainLife":{"amount":4}}"#;
const BURN: &str = r#"{"DealDamage":{"to":"ModesChooser","amount":4}}"#;
const SHRINK: &str = r#"{"PutCounters":{"on":{"Each":[{"Type":"Creature"},{"ControlledBy":"ModesChooser"}]},"counter":"-1/-1"}}"#;

/// A part of a text and what stands there in a near miss.
type Swaps<'a> = &'a [(&'a str, &'a str)];

#[rstest]
#[case::what_you_do(
    modal(OPPONENT, &[DRAW, LIFE]),
    "An opponent chooses one \u{2014}\n\u{2022} You draw three cards.\n\u{2022} You gain 4 life.",
    &[
        ("An opponent chooses", "Choose"),
        ("one \u{2014}", "one or both \u{2014}"),
        ("You draw", "That player draws"),
        ("three", "two"),
    ],
    &[(r#""who":"Opponents","#, ""), ("Opponents", "ActivePlayer"), (DRAW, LIFE)],
)]
#[case::what_it_does_to_who_chose(
    modal(OPPONENT, &[LIFE, BURN]),
    "An opponent chooses one \u{2014}\n\u{2022} You gain 4 life.\n\u{2022} ~ deals 4 damage to that player.",
    &[("that player", "you"), ("that player", "each opponent"), ("An opponent chooses", "Choose")],
    &[("ModesChooser", "You"), ("ModesChooser", "Opponents"), (r#""who":"Opponents","#, "")],
)]
#[case::what_who_chose_controls(
    modal(OPPONENT, &[LIFE, SHRINK]),
    "An opponent chooses one \u{2014}\n\u{2022} You gain 4 life.\n\u{2022} Put a -1/-1 counter on each creature that player controls.",
    &[("that player controls", "you control"), ("that player controls", "your opponents control")],
    &[("ModesChooser", "You"), ("ModesChooser", "Opponents"), (r#""ControlledBy""#, r#""OwnedBy""#)],
)]
fn cl18_modes_an_opponent_chooses(
    #[case] data: String,
    #[case] clause: &str,
    #[case] clauses: Swaps<'_>,
    #[case] swaps: Swaps<'_>,
) {
    assert!(clx_says(&ability(&data), clause), "{clause}");
    for (from, to) in clauses {
        let near = clause.replacen(from, to, 1);
        assert_ne!(near, clause, "{from}");
        assert!(!clx_says(&ability(&data), &near), "accepted: {near}");
    }
    for (from, to) in swaps {
        let near = data.replace(from, to);
        assert_ne!(near, data, "{from}");
        assert!(!clx_says(&ability(&near), clause), "accepted: {near}");
    }
}
