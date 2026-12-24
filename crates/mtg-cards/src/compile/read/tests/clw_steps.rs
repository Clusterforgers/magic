//! Goal: steps that have nothing to do with each other are written one after the other, a target its quality decides
//! about is chosen first, a card put onto the battlefield and a quality only some writers word are written everywhere,
//! and a translator's shape is written as the plain one; and a step of another object, another amount or another order
//! never is.
use rstest::rstest;

use super::*;

/// The permanent cards among the milled ones, as the translator writes them.
const FROM_MILLED: &str = r#"{"Mill":{"count":2,"as":"milled"}},{"Choose":{"from":{"Each":[{"Is":{"Bound":"milled"}},{"AnyOf":[{"Type":"Artifact"},{"Type":"Battle"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"}]},{"AnyOf":[{"In":"Graveyard"},{"In":"Exile"}]},{"OwnedBy":"You"}]},"count":{"min":0,"max":1},"as":"picked"}}"#;

/// A spell with one target creature and the steps.
fn on_a_creature(steps: &str) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Type":"Creature"}}]}}}}],"effects":[{steps}]}}}}"#
    )
}

/// The steps under the number of the target that is an artifact creature.
fn if_artifact(number: u8, steps: &str) -> String {
    format!(
        r#"{{"If":{{"condition":{{"Compare":{{"left":{{"CountOf":{{"of":{{"Target":0}},"filter":[{{"Type":"Creature"}},{{"Type":"Artifact"}}]}}}},"op":"Eq","right":{number}}}}},"then":[{steps}]}}}}"#
    )
}

/// Damage to the target.
fn damage(amount: u8) -> String {
    format!(r#"{{"DealDamage":{{"to":{{"Target":0}},"amount":{amount}}}}}"#)
}

#[rstest]
#[case::a_run_after_another(
    format!(r#"{{"Spell":{{"effects":[{FROM_MILLED},{{"Move":{{"what":{{"Bound":"picked"}},"to":"Hand"}}}},{{"GainLife":{{"amount":2}}}}]}}}}"#),
    &["Mill two cards. You may put a permanent card from among the milled cards into your hand. You gain 2 life."],
    &[
        "Mill two cards. You may put a permanent card from among the milled cards into your hand. You gain 3 life.",
        "Mill two cards. You may put a permanent card from among the milled cards into your hand. Each opponent gains 2 life.",
        "Mill two cards. You may put a permanent card from among the milled cards onto the battlefield. You gain 2 life.",
        "Mill two cards. Put a permanent card from among the milled cards into your hand. You gain 2 life.",
        "Mill two cards. You may put a permanent card from among the milled cards into your hand. If you do, you gain 2 life.",
    ]
)]
#[case::onto_the_battlefield(
    format!(r#"{{"Spell":{{"effects":[{FROM_MILLED},{{"Move":{{"what":{{"Bound":"picked"}},"to":{{"Battlefield":{{}}}}}}}}]}}}}"#),
    &["Mill two cards. You may put a permanent card from among them onto the battlefield."],
    &[
        "Mill two cards. You may put a permanent card from among them onto the battlefield tapped.",
        "Mill two cards. You may put a permanent card from among them into your hand.",
        "Mill two cards. You may put a creature card from among them onto the battlefield.",
    ]
)]
#[case::the_same_target_is_no_second_one(
    on_a_creature(r#"{"Tap":{"what":{"Target":0}}},{"Suspect":{"what":{"Target":0}}}"#),
    &["Tap target creature. Suspect it."],
    &[
        "Tap target creature. Suspect target creature.",
        "Suspect target creature. Tap it.",
        "Tap target creature. Suspect another target creature.",
    ]
)]
#[case::a_target_chosen_before_the_steps(
    on_a_creature(r#"{"If":{"condition":{"Matches":{"subject":{"Target":0},"selector":["Tapped"]}},"then":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"stun"}}}],"otherwise":[{"Tap":{"what":{"Target":0}}}]}}"#),
    &["Choose target creature. If it's tapped, put a stun counter on it. Otherwise, tap it."],
    &[
        "Choose target creature. If it's untapped, put a stun counter on it. Otherwise, tap it.",
        "Choose target creature. If it's tapped, tap it. Otherwise, put a stun counter on it.",
        "Choose target creature. If it's tapped, put a stun counter on it. Tap it.",
        "Choose target creature you control. If it's tapped, put a stun counter on it. Otherwise, tap it.",
    ]
)]
#[case::two_opposite_conditions(
    on_a_creature(&format!("{},{}", if_artifact(0, &damage(2)), if_artifact(1, &damage(4)))),
    &["~ deals 2 damage to target creature. If it's an artifact creature, ~ deals 4 damage to it instead."],
    &[
        "~ deals 4 damage to target creature. If it's an artifact creature, ~ deals 2 damage to it instead.",
        "~ deals 2 damage to target creature. If it's an artifact creature, ~ deals 4 damage to it.",
        "~ deals 2 damage to target creature. If it isn't an artifact creature, ~ deals 4 damage to it instead.",
    ]
)]
#[case::two_conditions_that_are_not_opposite(
    on_a_creature(&format!("{},{}", if_artifact(1, &damage(2)), if_artifact(1, &damage(4)))),
    &[],
    &["~ deals 2 damage to target creature. If it's an artifact creature, ~ deals 4 damage to it instead."]
)]
#[case::a_quality_of_an_events_object(
    r#"{"Triggered":{"when":{"Attacks":{"what":[{"Type":"Creature"},{"HasAttached":[{"Subtype":"Aura"}]},{"ControlledBy":"You"}]}},"effects":[{"Draw":{}}]}}"#.to_owned(),
    &["Whenever an enchanted creature you control attacks, draw a card."],
    &[
        "Whenever an equipped creature you control attacks, draw a card.",
        "Whenever a goaded creature you control attacks, draw a card.",
        "Whenever a creature you control attacks, draw a card.",
    ]
)]
fn steps_are_written_as_the_print_says_them(
    #[case] json: String,
    #[case] printed: &[&str],
    #[case] refused: &[&str],
) {
    let written = written_variants(&serde_json::from_str(&json).expect("an ability"));
    for text in printed {
        assert!(written.iter().any(|w| w == text), "{text}\n{written:#?}");
    }
    for text in refused {
        assert!(!written.iter().any(|w| w == text), "{text}\n{written:#?}");
    }
}
