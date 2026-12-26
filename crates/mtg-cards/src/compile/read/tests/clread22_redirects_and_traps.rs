//! Goal: damage dealt to another object or player instead is written with whom it would be dealt to, by what and which kind, under "as long as ~ is untapped" too, and a cast in place of the mana cost with what one opponent did this turn; the same words are never written for another hit, taker, kind, source, number, player or count.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// All damage of `damage` dealt to `to` instead, under the condition given ("" for none).
fn redirect(damage: &str, to: &str, condition: &str) -> String {
    format!(
        r#"{{"Replacement":{{"when":{{"Damage":{{{damage}}}}},"by":{{"Instead":[{{"DealDamage":{{"source":"Dealer","to":{to},"amount":"Triggering"}}}}]}}{condition}}}}}"#
    )
}

const UNTAPPED: &str =
    r#","condition":{"Compare":{"left":{"Count":["This","Untapped"]},"op":"Ge","right":1}}"#;
const TAPPED: &str =
    r#","condition":{"Compare":{"left":{"Count":["This","Tapped"]},"op":"Ge","right":1}}"#;
const ARTIFACTS: &str = r#""to":"You","source":[{"Type":"Artifact"}]"#;
const UNBLOCKED: &str = r#""to":"You","source":[{"Type":"Creature"},"Unblocked"]"#;
const UNBLOCKED_COMBAT: &str =
    r#""to":"You","source":[{"Type":"Creature"},"Unblocked"],"combat":true"#;
const HOST: &str = r#""to":"Attached""#;
const THIS: &str = r#""This""#;
const ITS_CONTROLLER: &str = r#"{"ControllerOf":"Attached"}"#;

const BY_ARTIFACTS: &str = "As long as this creature is untapped, all damage that would be dealt to you by artifacts is dealt to this creature instead.";
const BY_UNBLOCKED: &str = "As long as this creature is untapped, all damage that would be dealt to you by unblocked creatures is dealt to this creature instead.";
const COMBAT_BY_UNBLOCKED: &str = "As long as this creature is untapped, all combat damage that would be dealt to you by unblocked creatures is dealt to this creature instead.";
const TO_THE_CONTROLLER: &str =
    "All damage that would be dealt to enchanted creature is dealt to its controller instead.";

#[rstest]
#[case::by_artifacts(ARTIFACTS, THIS, UNTAPPED, BY_ARTIFACTS, true)]
#[case::by_unblocked(UNBLOCKED, THIS, UNTAPPED, BY_UNBLOCKED, true)]
#[case::combat(UNBLOCKED_COMBAT, THIS, UNTAPPED, COMBAT_BY_UNBLOCKED, true)]
#[case::to_the_controller(HOST, ITS_CONTROLLER, "", TO_THE_CONTROLLER, true)]
#[case::of_every_source(r#""to":"You""#, THIS, UNTAPPED, BY_ARTIFACTS, false)]
#[case::tapped(ARTIFACTS, THIS, TAPPED, BY_ARTIFACTS, false)]
#[case::always(ARTIFACTS, THIS, "", BY_ARTIFACTS, false)]
#[case::any_kind_for_combat(UNBLOCKED, THIS, UNTAPPED, COMBAT_BY_UNBLOCKED, false)]
#[case::combat_for_any_kind(UNBLOCKED_COMBAT, THIS, UNTAPPED, BY_UNBLOCKED, false)]
#[case::dealt_to_opponents(
    r#""to":"Opponents","source":[{"Type":"Artifact"}]"#,
    THIS,
    UNTAPPED,
    BY_ARTIFACTS,
    false
)]
#[case::to_the_opponents(ARTIFACTS, r#""Opponents""#, UNTAPPED, BY_ARTIFACTS, false)]
#[case::to_you(HOST, r#""You""#, "", TO_THE_CONTROLLER, false)]
#[case::to_the_auras_controller(HOST, r#"{"ControllerOf":"This"}"#, "", TO_THE_CONTROLLER, false)]
fn redirected_damage_is_written_as_it_is_dealt(
    #[case] damage: &str,
    #[case] to: &str,
    #[case] condition: &str,
    #[case] clause: &str,
    #[case] expected: bool,
) {
    let rules = redirect(damage, to, condition);
    let texts = written_variants(&ability(&rules));
    assert_eq!(written(&rules, clause), expected, "{texts:?}");
}

/// A cast for {U} in place of the mana cost while the condition holds.
fn trap(left: &str, op: &str, right: u32) -> String {
    format!(
        r#"{{"FreeCast":{{"condition":{{"Compare":{{"left":{left},"op":"{op}","right":{right}}}}},"cost":"{{U}}"}}}}"#
    )
}

/// How many of `who` had at least `least` permanents of the type enter under the control of `whose`.
fn entered(who: &str, kind: &str, whose: &str, least: u32) -> String {
    format!(
        r#"{{"Players":{{"PlayersWhere":{{"who":"{who}","test":{{"Compare":{{"left":{{"Tally":{{"event":"Entered","who":"EachPlayer","filter":[{{"Type":"{kind}"}},{{"ControlledBy":"{whose}"}}]}}}},"op":"Ge","right":{least}}}}}}}}}}}"#
    )
}

/// A count of the turn for the players.
fn tallied(who: &str, what: &str) -> String {
    format!(r#"{{"Tallied":{{"who":"{who}","what":"{what}"}}}}"#)
}

const TWO_LANDS: &str = "If an opponent had two or more lands enter the battlefield under their control this turn, you may pay {U} rather than pay this spell's mana cost.";
const TWO_CREATURES: &str = "If an opponent had two or more creatures enter the battlefield under their control this turn, you may pay {U} rather than pay this spell's mana cost.";
const LIFE: &str =
    "If an opponent gained life this turn, you may pay {U} rather than pay this spell's mana cost.";
const THREE_CARDS: &str = "If an opponent had three or more cards put into their graveyard from anywhere this turn, you may pay {U} rather than pay this spell's mana cost.";

#[rstest]
#[case::lands(entered("Opponents", "Land", "You", 2), "Ge", 1, TWO_LANDS, true)]
#[case::creatures(
    entered("Opponents", "Creature", "You", 2),
    "Ge",
    1,
    TWO_CREATURES,
    true
)]
#[case::life(tallied("Opponents", "LifeGainedTotal"), "Ge", 1, LIFE, true)]
#[case::cards(tallied("Opponents", "CardsGraved"), "Ge", 3, THREE_CARDS, true)]
#[case::another_type(entered("Opponents", "Creature", "You", 2), "Ge", 1, TWO_LANDS, false)]
#[case::three_lands(entered("Opponents", "Land", "You", 3), "Ge", 1, TWO_LANDS, false)]
#[case::any_player(entered("EachPlayer", "Land", "You", 2), "Ge", 1, TWO_LANDS, false)]
#[case::of_the_others(
    entered("Opponents", "Land", "Opponents", 2),
    "Ge",
    1,
    TWO_LANDS,
    false
)]
#[case::two_such_players(entered("Opponents", "Land", "You", 2), "Ge", 2, TWO_LANDS, false)]
#[case::no_such_player(entered("Opponents", "Land", "You", 2), "Le", 1, TWO_LANDS, false)]
#[case::all_opponents_together(
    r#"{"Tally":{"event":"Entered","who":"EachPlayer","filter":[{"Type":"Land"},{"ControlledBy":"Opponents"}]}}"#.to_owned(), "Ge", 2, TWO_LANDS, false)]
#[case::your_life(tallied("You", "LifeGainedTotal"), "Ge", 1, LIFE, false)]
#[case::two_life(tallied("Opponents", "LifeGainedTotal"), "Ge", 2, LIFE, false)]
#[case::creature_cards(
    tallied("Opponents", "CreatureCardsGraved"),
    "Ge",
    3,
    THREE_CARDS,
    false
)]
#[case::two_cards(tallied("Opponents", "CardsGraved"), "Ge", 2, THREE_CARDS, false)]
fn a_trap_is_written_with_what_one_opponent_did(
    #[case] left: String,
    #[case] op: &str,
    #[case] right: u32,
    #[case] clause: &str,
    #[case] expected: bool,
) {
    let rules = trap(&left, op, right);
    let texts = written_variants(&ability(&rules));
    assert_eq!(written(&rules, clause), expected, "{texts:?}");
}
