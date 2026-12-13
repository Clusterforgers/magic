//! Goal: the conditions and restrictions of activated abilities (gn1k) read into the DSL as the cards mean them and write back as the same text: facts of the turn, poison, power, what entered under your control, either of two conditions and three parts as a list; a near miss stays unread.
use rstest::rstest;

use super::*;
use crate::value::Condition;

/// A `{T}: Draw a card.` ability with the restriction sentence after it.
fn restricted(tail: &str) -> String {
    format!("{{T}}: Draw a card. {tail}")
}

/// The JSON of that ability with the condition and limit.
fn drawn(condition: &str, limit: &str) -> String {
    format!(
        r#"{{"Activated":{{"cost":["Tap"],"condition":{condition}{limit},"effects":[{{"Draw":{{}}}}]}}}}"#
    )
}

#[rstest]
#[case::corrupted(
    "Activate only if an opponent has three or more poison counters.",
    r#"{"Compare":{"left":{"HighestCounters":{"who":"Opponents","counter":"poison"}},"op":"Ge","right":3}}"#,
    ""
)]
#[case::corrupted_once_each_turn(
    "Activate only if an opponent has three or more poison counters and only once each turn.",
    r#"{"Compare":{"left":{"HighestCounters":{"who":"Opponents","counter":"poison"}},"op":"Ge","right":3}}"#,
    r#","limit":"OncePerTurn""#
)]
#[case::own_power(
    "Activate only if this creature's power is 4 or greater.",
    r#"{"Compare":{"left":{"Stat":{"of":"This","stat":"Power"}},"op":"Ge","right":4}}"#,
    ""
)]
#[case::instant_or_sorcery_cast(
    "Activate only if you've cast an instant or sorcery spell this turn.",
    r#"{"Compare":{"left":{"Tallied":{"who":"You","what":"InstantsAndSorceriesCast"}},"op":"Ge","right":1}}"#,
    ""
)]
#[case::three_instants_and_sorceries(
    "Activate only if you've cast three or more instant and/or sorcery spells this turn.",
    r#"{"Compare":{"left":{"Tallied":{"who":"You","what":"InstantsAndSorceriesCast"}},"op":"Ge","right":3}}"#,
    ""
)]
#[case::discarded(
    "Activate only if you've discarded a card this turn.",
    r#"{"Compare":{"left":{"Tallied":{"who":"You","what":"Discarded"}},"op":"Ge","right":1}}"#,
    ""
)]
#[case::discarded_without_have(
    "Activate only if you discarded a card this turn.",
    r#"{"Compare":{"left":{"Tallied":{"who":"You","what":"Discarded"}},"op":"Ge","right":1}}"#,
    ""
)]
#[case::token_created(
    "Activate only if you created a token this turn.",
    r#"{"Compare":{"left":{"Tally":{"event":"TokenCreated","who":"You","filter":[]}},"op":"Ge","right":1}}"#,
    ""
)]
#[case::owned_in_exile(
    "Activate only if you own a card in exile.",
    r#"{"Compare":{"left":{"Count":[{"In":"Exile"},{"OwnedBy":"You"}]},"op":"Ge","right":1}}"#,
    ""
)]
#[case::blocked(
    "Activate only if this creature is blocked.",
    r#"{"Matches":{"subject":"This","selector":["Blocked"]}}"#,
    ""
)]
#[case::attacking_or_blocking(
    "Activate only if this creature is attacking or blocking and only once each turn.",
    r#"{"Matches":{"subject":"This","selector":[{"AnyOf":["Attacking","Blocking"]}]}}"#,
    r#","limit":"OncePerTurn""#
)]
#[case::enchanted_land_untapped(
    "Activate only if enchanted land is untapped.",
    r#"{"Matches":{"subject":"Attached","selector":["Untapped"]}}"#,
    ""
)]
#[case::an_artifact_entered(
    "Activate only if an artifact entered the battlefield under your control this turn.",
    r#"{"Compare":{"left":{"Tally":{"event":"Entered","who":"EachPlayer","filter":[{"Type":"Artifact"},{"ControlledBy":"You"}]}},"op":"Ge","right":1}}"#,
    ""
)]
#[case::you_had_a_creature_enter(
    "Activate only if you had a creature enter the battlefield under your control this turn.",
    r#"{"Compare":{"left":{"Tally":{"event":"Entered","who":"EachPlayer","filter":[{"Type":"Creature"},{"ControlledBy":"You"}]}},"op":"Ge","right":1}}"#,
    ""
)]
#[case::this_or_another_artifact(
    "Activate only if this artifact or another artifact entered the battlefield under your control this turn.",
    r#"{"Compare":{"left":{"Tally":{"event":"Entered","who":"EachPlayer","filter":[{"Type":"Artifact"},{"ControlledBy":"You"}]}},"op":"Ge","right":1}}"#,
    ""
)]
#[case::another_creature_entered(
    "Activate only if another creature entered the battlefield under your control this turn.",
    r#"{"Compare":{"left":{"Tally":{"event":"Entered","who":"EachPlayer","filter":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]}},"op":"Ge","right":1}}"#,
    ""
)]
#[case::you_had_another_creature_enter(
    "Activate only if you had another creature enter the battlefield under your control this turn.",
    r#"{"Compare":{"left":{"Tally":{"event":"Entered","who":"EachPlayer","filter":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]}},"op":"Ge","right":1}}"#,
    ""
)]
#[case::two_creatures_entered(
    "Activate only if two or more creatures entered the battlefield under your control this turn.",
    r#"{"Compare":{"left":{"Tally":{"event":"Entered","who":"EachPlayer","filter":[{"Type":"Creature"},{"ControlledBy":"You"}]}},"op":"Ge","right":2}}"#,
    ""
)]
#[case::subtypes_entered(
    "Activate only if a Bird, Frog, Otter, or Rat entered the battlefield under your control this turn.",
    r#"{"Compare":{"left":{"Tally":{"event":"Entered","who":"EachPlayer","filter":[{"AnyOf":[{"Subtype":"Bird"},{"Subtype":"Frog"},{"Subtype":"Otter"},{"Subtype":"Rat"}]},{"ControlledBy":"You"}]}},"op":"Ge","right":1}}"#,
    ""
)]
#[case::either_condition(
    "Activate only if this land entered this turn or if you control a basic land.",
    r#"{"Any":[{"Matches":{"subject":"This","selector":["EnteredThisTurn"]}},{"Compare":{"left":{"Count":[{"Type":"Land"},{"Supertype":"Basic"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}]}"#,
    ""
)]
fn activation_conditions_read_as_the_card_means_them(
    #[case] tail: &str,
    #[case] condition: &str,
    #[case] limit: &str,
) {
    reads_as(
        &restricted(tail),
        ClauseKind::Activated,
        false,
        &drawn(condition, limit),
    );
}

#[test]
fn three_restrictions_read_as_a_list() {
    let text = restricted(
        "Activate only during combat, only if you created a token this turn, and only once each turn.",
    );
    let read = golden(&text, ClauseKind::Activated, false);
    let Ability::Activated {
        condition: Some(Condition::All(held)),
        limit: Some(crate::ability::Limit::OncePerTurn),
        ..
    } = read
    else {
        panic!("{text}: {read:?}");
    };
    assert_eq!(held.len(), 2, "{text}");
}

#[rstest]
#[case::poison_of_a_player(
    "{T}: Draw a card. Activate only if a player has three or more poison counters."
)]
#[case::power_or_less("{T}: Draw a card. Activate only if this creature's power is 4 or less.")]
#[case::entered_under_an_opponent(
    "{T}: Draw a card. Activate only if an artifact entered the battlefield under an opponent's control this turn."
)]
fn a_near_miss_stays_unread(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Activated, false), None, "{text}");
}
