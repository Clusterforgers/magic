//! Goal: a trigger whose intervening "if" names the attached creature writes that creature as "it" or "that creature" in
//! the step after it (Narcolepsy, Howl of the Hunt, gn1je); another object, a step before the "if" or another step never
//! reads back as the clause.
use rstest::rstest;

use super::*;

fn reads(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// A trigger with an intervening "if" over the attached creature.
fn trigger(when: &str, kind: &str, effects: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{when},"if":{{"Compare":{{"left":{{"Count":[{kind}]}},"op":"Eq","right":1}}}},"effects":{effects}}}}}"#
    )
}

const UPKEEP: &str = r#"{"StepBegins":{"step":"Upkeep"}}"#;
const ENTERS: &str = r#"{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#;
const UNTAPPED: &str = r#"{"Type":"Creature"},{"Is":"Attached"},"Untapped""#;
const WOLF: &str = r#"{"Is":"Attached"},{"AnyOf":[{"Subtype":"Wolf"},{"Subtype":"Werewolf"}]}"#;
const TAP: &str = r#"[{"Tap":{"what":"Attached"}}]"#;
const UNTAP: &str = r#"[{"Untap":{"what":"Attached"}}]"#;

#[rstest]
#[case::narcolepsy(&trigger(UPKEEP, UNTAPPED, TAP), "At the beginning of each upkeep, if enchanted creature is untapped, tap it.", true)]
#[case::tap_that_creature(&trigger(UPKEEP, UNTAPPED, TAP), "At the beginning of each upkeep, if enchanted creature is untapped, tap that creature.", true)]
#[case::howl_of_the_hunt(&trigger(ENTERS, WOLF, UNTAP), "When this Aura enters, if enchanted creature is a Wolf or Werewolf, untap that creature.", true)]
#[case::howl_as_it(&trigger(ENTERS, WOLF, UNTAP), "When this Aura enters, if enchanted creature is a Wolf or Werewolf, untap it.", true)]
#[case::untap_for_tap(&trigger(UPKEEP, UNTAPPED, UNTAP), "At the beginning of each upkeep, if enchanted creature is untapped, tap it.", false)]
#[case::tapped_for_untapped(&trigger(UPKEEP, &UNTAPPED.replace("Untapped", "Tapped"), TAP), "At the beginning of each upkeep, if enchanted creature is untapped, tap it.", false)]
#[case::the_card_itself(&trigger(UPKEEP, UNTAPPED, r#"[{"Tap":{"what":"This"}}]"#), "At the beginning of each upkeep, if enchanted creature is untapped, tap it.", false)]
#[case::another_land(&trigger(UPKEEP, UNTAPPED, TAP), "At the beginning of each upkeep, if enchanted creature is untapped, tap that land.", false)]
fn the_attached_creature_is_it_after_the_if(
    #[case] json: &str,
    #[case] clause: &str,
    #[case] expected: bool,
) {
    assert_eq!(reads(json, clause), expected, "{clause}");
}
