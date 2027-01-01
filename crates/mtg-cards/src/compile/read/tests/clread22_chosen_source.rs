//! Goal: a shield against a source of your choice is written with whom it protects, how long it goes on, who takes the damage instead and what follows damage from a source of a color; the words are refused when the rules protect another, last for one damage instead of all, ask another color, do another step, gain at once what an ability on the stack gains, or leave a target unnamed.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// A spell with the targets that chooses a source and shields `to` from it.
fn shield(targets: &str, to: &str, by: &str) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{targets}],"effects":[{{"Choose":{{"from":{{"Each":[{{"AnyOf":[{{"In":"Battlefield"}},{{"In":"Stack"}},{{"In":"Command"}}]}}]}},"as":"source"}}}},{{"Shield":{{"when":{{"Damage":{{"to":{to},"source":[{{"Is":{{"Bound":"source"}}}}]}}}},"by":{by},"duration":"UntilEndOfTurn"}}}}]}}}}"#
    )
}

/// What follows damage from a source of the colors, under `PreventNextAnd` or `PreventedAnd`.
fn follow(kind: &str, colors: &str, step: &str) -> String {
    format!(
        r#"{{"{kind}":[{{"If":{{"condition":{{"Matches":{{"subject":{{"Bound":"source"}},"selector":[{colors}]}}}},"then":[{step}]}}}}]}}"#
    )
}

const NEXT: &str = "PreventNextAnd";
const ALL: &str = "PreventedAnd";
const RED: &str = r#"{"Color":"Red"}"#;
const BLACK: &str = r#"{"Color":"Black"}"#;
const BLACK_OR_RED: &str = r#"{"AnyOf":[{"Color":"Black"},{"Color":"Red"}]}"#;
const GAIN: &str = r#"{"GainLife":{"amount":"Triggering"}}"#;
const GAIN_ON_THE_STACK: &str =
    r#"{"Reflexive":{"effects":[{"GainLife":{"amount":"Triggering"}}]}}"#;
const LOSE: &str = r#"{"LoseLife":{"amount":"Triggering"}}"#;
const BURN: &str = r#"{"DealDamage":{"source":"This","to":{"ControllerOf":{"Bound":"source"}},"amount":"Triggering"}}"#;
const BURN_ALL: &str = r#"{"DealDamage":{"source":"This","to":"Opponents","amount":"Triggering"}}"#;

const ANY: &str = r#"{"what":"AnyTarget"}"#;
const TARGET: &str = r#"{"Target":0}"#;
const YOU: &str = r#""You""#;
const YOU_AND_YOURS: &str =
    r#"{"Union":["You",{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}]}"#;

const PASSAGE: &str = "The next time a source of your choice would deal damage to any target this turn, prevent that damage. If damage from a red source is prevented this way, ~ deals that much damage to the source's controller.";
const BANE: &str = "The next time a source of your choice would deal damage to you and/or creatures you control this turn, prevent that damage. If damage from a black source is prevented this way, you gain that much life.";
const MINISTRATION: &str = "Prevent all damage that would be dealt to you this turn by a source of your choice. Whenever damage from a black or red source is prevented this way this turn, you gain that much life.";

#[rstest]
#[case::burns_the_controller(ANY, TARGET, follow(NEXT, RED, BURN), PASSAGE, true)]
#[case::you_and_yours("", YOU_AND_YOURS, follow(NEXT, BLACK, GAIN), BANE, true)]
#[case::every_time(
    "",
    YOU,
    follow(ALL, BLACK_OR_RED, GAIN_ON_THE_STACK),
    MINISTRATION,
    true
)]
#[case::gained_at_once("", YOU, follow(ALL, BLACK_OR_RED, GAIN), MINISTRATION, false)]
#[case::another_color(ANY, TARGET, follow(NEXT, BLACK, BURN), PASSAGE, false)]
#[case::every_opponent(ANY, TARGET, follow(NEXT, RED, BURN_ALL), PASSAGE, false)]
#[case::an_unnamed_target(ANY, YOU, follow(NEXT, RED, BURN), PASSAGE, false)]
#[case::you_alone("", YOU, follow(NEXT, BLACK, GAIN), BANE, false)]
#[case::life_lost("", YOU_AND_YOURS, follow(NEXT, BLACK, LOSE), BANE, false)]
#[case::the_next_time_only("", YOU, follow(NEXT, BLACK_OR_RED, GAIN), MINISTRATION, false)]
#[case::one_color("", YOU, follow(ALL, RED, GAIN_ON_THE_STACK), MINISTRATION, false)]
fn a_shield_is_written_with_what_follows(
    #[case] targets: &str,
    #[case] to: &str,
    #[case] by: String,
    #[case] clause: &str,
    #[case] expected: bool,
) {
    let rules = shield(targets, to, &by);
    let texts = written_variants(&ability(&rules));
    assert_eq!(written(&rules, clause), expected, "{texts:?}");
}

const YOURS: &str = r#"{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}"#;
const CREATURE: &str = r#"{"what":{"Object":[{"Type":"Creature"}]}}"#;
const ANOTHER: &str =
    r#"{"what":{"Another":{"what":{"Object":[{"Type":"Creature"}]},"earlier":[0]}}}"#;
const TO_THE_SECOND: &str = r#"{"Redirect":{"to":{"Target":1}}}"#;
const ELSEWHERE: &str = "All damage that would be dealt this turn to target creature you control by a source of your choice is dealt to another target creature instead.";

#[rstest]
#[case::another_creature(YOURS, ANOTHER, TARGET, TO_THE_SECOND, true)]
#[case::the_same_may_be_chosen(YOURS, CREATURE, TARGET, TO_THE_SECOND, false)]
#[case::any_creature(CREATURE, ANOTHER, TARGET, TO_THE_SECOND, false)]
#[case::the_other_way(
    YOURS,
    ANOTHER,
    r#"{"Target":1}"#,
    r#"{"Redirect":{"to":{"Target":0}}}"#,
    false
)]
#[case::back_to_the_first(YOURS, ANOTHER, TARGET, r#"{"Redirect":{"to":{"Target":0}}}"#, false)]
fn damage_goes_to_the_other_target(
    #[case] first: &str,
    #[case] second: &str,
    #[case] to: &str,
    #[case] by: &str,
    #[case] expected: bool,
) {
    let rules = shield(&format!("{first},{second}"), to, by);
    let texts = written_variants(&ability(&rules));
    assert_eq!(written(&rules, ELSEWHERE), expected, "{texts:?}");
}
