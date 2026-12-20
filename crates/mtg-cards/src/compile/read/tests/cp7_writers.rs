//! Goal: a conditional step reads back as printed wherever the print puts its condition, whatever the step: before it, after "Then", after the step ("X if C", "Then X if C"), as "unless" for a condition that does not hold, and two steps under opposite conditions as a step and the one that replaces it ("X. If C, instead Y.", "X. If C, Y instead.", "X instead if C.", "If C, Y. Otherwise, X."), with "also" and "that" and the target's noun in the replacing step; a number a condition picks reads as the step and the step that replaces it; how the spell itself was cast reads of "this spell" and an activation's mana of "this ability"; the wrong polarity, another number, "unless" for a condition that holds and "instead" between conditions that are not opposite never do.
use rstest::rstest;

use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn cp7_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

/// A spell with the targets and the steps.
fn spell(targets: &str, effects: &str) -> String {
    format!(r#"{{"Spell":{{"targets":{targets},"effects":{effects}}}}}"#)
}

/// A combat damage trigger of this creature with the steps.
fn combat_damage(effects: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"DealsDamage":{{"source":["This"],"to":"EachPlayer","combat":true}}}},"effects":{effects}}}}}"#
    )
}

/// The count of cards in your graveyard compared with a number.
fn graveyard(op: &str, right: i64) -> String {
    format!(
        r#"{{"Compare":{{"left":{{"Count":[{{"OwnedBy":"You"}},{{"In":"Graveyard"}}]}},"op":"{op}","right":{right}}}}}"#
    )
}

/// Whether this spell was cast from your hand, counted to one or none.
fn from_hand(right: i64) -> String {
    format!(
        r#"{{"CountOf":{{"subject":"This","selector":[{{"WasCast":{{"from":"Hand"}}}},{{"OwnedBy":"You"}}],"op":"Eq","right":{right}}}}}"#
    )
}

/// A step under the condition.
fn when(condition: &str, then: &str) -> String {
    format!(r#"{{"If":{{"condition":{condition},"then":[{then}]}}}}"#)
}

/// A step under the condition and the one taken otherwise.
fn either(condition: &str, then: &str, otherwise: &str) -> String {
    format!(r#"{{"If":{{"condition":{condition},"then":[{then}],"otherwise":[{otherwise}]}}}}"#)
}

const DRAW: &str = r#"{"Draw":{}}"#;
const DRAW_TWO: &str = r#"{"Draw":{"count":2}}"#;
const DISCARD: &str = r#"{"Discard":{}}"#;
const ONE_CREATURE: &str = r#"[{"what":{"Object":[{"Type":"Creature"}]}}]"#;
const ONE_ARTIFACT: &str = r#"[{"what":{"Object":[{"Type":"Artifact"}]}}]"#;
const ONE_SPELL: &str = r#"[{"what":{"Object":["Spell"]}}]"#;
const PUMP: &str = r#"{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}}"#;
const DEATHTOUCH: &str = r#"{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Deathtouch"}],"duration":"UntilEndOfTurn"}}"#;
const TREASURE_SPENT: &str = r#"{"Compare":{"left":{"ManaSpent":{"of":null,"from":{"subtypes":["Treasure"]}}},"op":"Ge","right":1}}"#;

/// Destroys the target if its mana value is at most the number the kicker picks.
fn destroy_up_to(kicked: i64, unkicked: i64) -> String {
    format!(
        r#"[{{"If":{{"condition":{{"Compare":{{"left":{{"Stat":{{"of":{{"Target":0}},"stat":"ManaValue"}}}},"op":"Le","right":{{"When":{{"condition":"Kicked","then":{kicked},"otherwise":{unkicked}}}}}}}}},"then":[{{"Destroy":{{"what":{{"Target":0}}}}}}]}}}}]"#
    )
}

#[rstest]
#[case::unless_after_then(
    combat_damage(&format!("[{DRAW},{}]", when(&graveyard("Le", 6), DISCARD))),
    "Whenever ~ deals combat damage to a player, draw a card. Then discard a card unless there are seven or more cards in your graveyard.",
    true
)]
#[case::unless_of_another_number(
    combat_damage(&format!("[{DRAW},{}]", when(&graveyard("Le", 6), DISCARD))),
    "Whenever ~ deals combat damage to a player, draw a card. Then discard a card unless there are six or more cards in your graveyard.",
    false
)]
#[case::unless_of_a_condition_that_holds(
    combat_damage(&format!("[{DRAW},{}]", when(&graveyard("Ge", 7), DISCARD))),
    "Whenever ~ deals combat damage to a player, draw a card. Then discard a card unless there are seven or more cards in your graveyard.",
    false
)]
#[case::trailing_if(
    combat_damage(&format!("[{DRAW},{}]", when(&graveyard("Ge", 7), DISCARD))),
    "Whenever ~ deals combat damage to a player, draw a card. Then discard a card if there are seven or more cards in your graveyard.",
    true
)]
#[case::then_if(
    combat_damage(&format!("[{DRAW},{}]", when(&graveyard("Ge", 7), DISCARD))),
    "Whenever ~ deals combat damage to a player, draw a card. Then if there are seven or more cards in your graveyard, discard a card.",
    true
)]
#[case::instead_after_the_step(
    spell("[]", &format!("[{},{}]", when(&from_hand(1), DRAW), when(&from_hand(0), DRAW_TWO))),
    "Draw a card. If this spell wasn't cast from your hand, draw two cards instead.",
    true
)]
#[case::instead_of_the_wrong_polarity(
    spell("[]", &format!("[{},{}]", when(&from_hand(1), DRAW), when(&from_hand(0), DRAW_TWO))),
    "Draw a card. If this spell was cast from your hand, draw two cards instead.",
    false
)]
#[case::instead_said_first(
    spell("[]", &format!("[{},{}]", when(&from_hand(1), DRAW), when(&from_hand(0), DRAW_TWO))),
    "Draw a card. If this spell wasn't cast from your hand, instead draw two cards.",
    true
)]
#[case::instead_said_last(
    spell("[]", &format!("[{},{}]", when(&from_hand(1), DRAW), when(&from_hand(0), DRAW_TWO))),
    "Draw a card. Draw two cards instead if this spell wasn't cast from your hand.",
    true
)]
#[case::a_second_condition_that_does_not_hold(
    spell("[]", &format!("[{},{}]", when(&from_hand(1), DRAW), when(&graveyard("Le", 6), DISCARD))),
    "If this spell was cast from your hand, draw a card. If there are fewer than seven cards in your graveyard, discard a card.",
    true
)]
#[case::instead_between_conditions_not_opposite(
    spell("[]", &format!("[{},{}]", when(&from_hand(1), DRAW), when(&graveyard("Ge", 7), DRAW_TWO))),
    "Draw a card. If there are seven or more cards in your graveyard, draw two cards instead.",
    false
)]
#[case::kicked_instead(
    spell(r#"[{"what":{"Object":[{"Type":"Creature"}]}},{"what":"Player"}]"#, &format!("[{}]", either(r#""Kicked""#, r#"{"PhaseOut":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Target":1}}]}}}"#, r#"{"PhaseOut":{"what":{"Target":0}}}"#))),
    "Target creature phases out. If this spell was kicked, each creature target player controls phases out instead.",
    true
)]
#[case::picked_number(
    spell(ONE_ARTIFACT, &destroy_up_to(5, 2)),
    "Destroy target artifact if its mana value is 2 or less. If this spell was kicked, destroy that artifact if its mana value is 5 or less instead.",
    true
)]
#[case::picked_number_the_other_way(
    spell(ONE_ARTIFACT, &destroy_up_to(2, 5)),
    "Destroy target artifact if its mana value is 2 or less. If this spell was kicked, destroy that artifact if its mana value is 5 or less instead.",
    false
)]
#[case::treasure_mana_of_a_spell(
    spell(ONE_CREATURE, &format!("[{PUMP},{}]", when(TREASURE_SPENT, DEATHTOUCH))),
    "Target creature gets +2/+0 until end of turn. If mana from a Treasure was spent to cast this spell, it also gains deathtouch until end of turn.",
    true
)]
#[case::cast_from_anywhere_else(
    spell("[]", &format!("[{DRAW},{}]", when(r#"{"CountOf":{"subject":"This","selector":[{"WasCast":{}},{"AnyOf":[{"Not":{"WasCast":{"from":"Hand"}}},{"Not":{"OwnedBy":"You"}}]}],"op":"Eq","right":1}}"#, DRAW_TWO))),
    "Draw a card. Then if this spell was cast from anywhere other than your hand, draw two cards.",
    true
)]
#[case::counter_that_spell_instead(
    spell(ONE_SPELL, &format!("[{}]", either(r#"{"Compare":{"left":{"Counters":{"on":{"ControllerOf":{"Target":0}},"counter":"poison"}},"op":"Ge","right":3}}"#, r#"{"Counter":{"what":{"Target":0}}}"#, r#"{"Pay":{"who":{"ControllerOf":{"Target":0}},"cost":"{2}","unpaid":[{"Counter":{"what":{"Target":0}}}]}}"#))),
    "Counter target spell unless its controller pays {2}. Counter that spell instead if its controller has three or more poison counters.",
    true
)]
#[case::steps_under_one_condition(
    spell("[]", &format!("[{},{}]", when(&from_hand(0), DRAW), when(&from_hand(0), DISCARD))),
    "If this spell wasn't cast from your hand, draw a card, then discard a card.",
    true
)]
#[case::steps_under_one_condition_said_of_the_other(
    spell("[]", &format!("[{},{}]", when(&from_hand(0), DRAW), when(&from_hand(0), DISCARD))),
    "If this spell was cast from your hand, draw a card, then discard a card.",
    false
)]
#[case::picked_number_of_a_spell(
    spell(ONE_SPELL, &destroy_up_to(4, 2).replace(r#"{"Destroy":{"what":{"Target":0}}}"#, r#"{"Counter":{"what":{"Target":0}}}"#)),
    "Counter target spell if its mana value is 2 or less. If this spell was kicked, counter that spell if its mana value is 4 or less instead.",
    true
)]
#[case::an_empty_library(
    r#"{"Loyalty":{"cost":{"Minus":8},"effects":[{"Draw":{"count":7}},{"If":{"condition":{"Compare":{"left":{"Count":[{"In":"Library"},{"OwnedBy":"You"}]},"op":"Eq","right":0}},"then":[{"WinGame":{}}]}}]}}"#.to_owned(),
    "−8: Draw seven cards. Then if your library has no cards in it, you win the game.",
    true
)]
#[case::a_library_of_one_card(
    r#"{"Loyalty":{"cost":{"Minus":8},"effects":[{"Draw":{"count":7}},{"If":{"condition":{"Compare":{"left":{"Count":[{"In":"Library"},{"OwnedBy":"You"}]},"op":"Le","right":1}},"then":[{"WinGame":{}}]}}]}}"#.to_owned(),
    "−8: Draw seven cards. Then if your library has no cards in it, you win the game.",
    false
)]
fn a_conditional_step_reads_where_the_print_puts_its_condition(
    #[case] json: String,
    #[case] clause: &str,
    #[case] written: bool,
) {
    assert_eq!(cp7_written(&json, clause), written, "{clause}");
}

#[rstest]
#[case::held(
    r#"{"StartingPlayer":"You"}"#,
    "Draw a card. If you were the starting player, draw two cards."
)]
#[case::not_held(
    r#"{"Not":{"StartingPlayer":"You"}}"#,
    "Draw a card. If you weren't the starting player, draw two cards."
)]
#[case::monarch(
    r#"{"Monarch":"You"}"#,
    "Draw a card. If you're the monarch, draw two cards."
)]
#[case::not_monarch(
    r#"{"Not":{"Monarch":"You"}}"#,
    "Draw a card. Draw two cards unless you're the monarch."
)]
#[case::initiative(
    r#"{"Initiative":"You"}"#,
    "Draw a card. If you have the initiative, draw two cards."
)]
#[case::not_initiative(
    r#"{"Not":{"Initiative":"You"}}"#,
    "Draw a card. Draw two cards unless you have the initiative."
)]
#[case::blessing(
    r#"{"CitysBlessing":"You"}"#,
    "Draw a card. If you have the city's blessing, draw two cards."
)]
#[case::not_blessing(
    r#"{"Not":{"CitysBlessing":"You"}}"#,
    "Draw a card. Draw two cards unless you have the city's blessing."
)]
fn each_stand_in_reads_in_its_one_wording(#[case] condition: &str, #[case] clause: &str) {
    let json = spell("[]", &format!("[{DRAW},{}]", when(condition, DRAW_TWO)));
    assert!(cp7_written(&json, clause), "{clause}");
}

/// The words of a condition in an ability of the kind.
fn cp7_condition_words(condition: &str, kind: &str) -> Vec<String> {
    let json = match kind {
        "activated" => r#"{"Activated":{"cost":"{2}","effects":[]}}"#,
        "triggered" => {
            r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[]}}"#
        }
        _ => r#"{"Spell":{"effects":[]}}"#,
    };
    let condition: serde_json::Value = serde_json::from_str(condition).expect("a condition");
    let targets = serde_json::json!([{ "what": { "Object": [{ "Type": "Artifact" }] } }]);
    super::super::cp7_conditions::cp7_words(&condition, &[], &targets, &ability(json))
}

#[rstest]
#[case::treasure_of_a_spell(
    TREASURE_SPENT,
    "spell",
    "mana from a Treasure was spent to cast this spell",
    true
)]
#[case::treasure_of_an_activation(
    TREASURE_SPENT,
    "activated",
    "mana from a Treasure was spent to activate this ability",
    true
)]
#[case::treasure_of_an_activation_as_a_cast(
    TREASURE_SPENT,
    "activated",
    "mana from a Treasure was spent to cast this spell",
    false
)]
#[case::treasure_of_a_spell_as_an_activation(
    TREASURE_SPENT,
    "spell",
    "mana from a Treasure was spent to activate this ability",
    false
)]
#[case::treasure_of_a_permanent(
    TREASURE_SPENT,
    "triggered",
    "mana from a Treasure was spent to cast it",
    true
)]
#[case::snow(r#"{"Compare":{"left":{"ManaSpent":{"of":null,"from":{"supertypes":["Snow"]}}},"op":"Ge","right":1}}"#, "triggered", "{S} was spent to cast this spell", true)]
#[case::two_colors(
    r#"{"All":[{"ManaSpent":"Red"},{"ManaSpent":"Green"}]}"#,
    "spell",
    "{R}{G} was spent to cast this spell",
    true
)]
#[case::one_color_of_two(
    r#"{"All":[{"ManaSpent":"Red"}]}"#,
    "spell",
    "{R} was spent to cast this spell",
    false
)]
#[case::from_exile(r#"{"CountOf":{"subject":"This","selector":[{"WasCast":{"from":"Exile"}}],"op":"Eq","right":1}}"#, "spell", "this spell was cast from exile", true)]
#[case::not_from_hand(r#"{"CountOf":{"subject":"This","selector":[{"WasCast":{"from":"Hand"}},{"OwnedBy":"You"}],"op":"Eq","right":0}}"#, "spell", "this spell wasn't cast from your hand", true)]
#[case::from_any_hand(r#"{"CountOf":{"subject":"This","selector":[{"WasCast":{"from":"Hand"}}],"op":"Eq","right":1}}"#, "spell", "this spell was cast from your hand", false)]
#[case::gift_not_promised(
    r#"{"Compare":{"left":"Promised","op":"Eq","right":0}}"#,
    "spell",
    "the gift wasn't promised",
    true
)]
#[case::gift_promised(
    r#"{"Compare":{"left":"Promised","op":"Ge","right":1}}"#,
    "spell",
    "the gift wasn't promised",
    false
)]
#[case::not_kicked(
    r#"{"Compare":{"left":"Kicks","op":"Eq","right":0}}"#,
    "spell",
    "this spell wasn't kicked",
    true
)]
#[case::kicked_spell_by_pronoun(r#""Kicked""#, "spell", "she was kicked", false)]
#[case::revolt(r#"{"Compare":{"left":{"Tallied":{"who":"You","what":"PermanentsLeftUnder"}},"op":"Ge","right":1}}"#, "spell", "a permanent left the battlefield under your control this turn", true)]
#[case::two_permanents_left(r#"{"Compare":{"left":{"Tallied":{"who":"You","what":"PermanentsLeftUnder"}},"op":"Ge","right":2}}"#, "spell", "a permanent left the battlefield under your control this turn", false)]
#[case::an_empty_library(
    r#"{"Compare":{"left":{"Count":[{"OwnedBy":"You"},{"In":"Library"}]},"op":"Eq","right":0}}"#,
    "activated",
    "your library has no cards in it",
    true
)]
#[case::an_opponent_s_empty_library(r#"{"Compare":{"left":{"Count":[{"OwnedBy":"Opponents"},{"In":"Library"}]},"op":"Eq","right":0}}"#, "activated", "your library has no cards in it", false)]
#[case::target_mana_value(
    r#"{"Compare":{"left":{"Stat":{"of":{"Target":0},"stat":"ManaValue"}},"op":"Le","right":2}}"#,
    "spell",
    "its mana value is 2 or less",
    true
)]
fn a_condition_is_said_as_its_ability_says_it(
    #[case] condition: &str,
    #[case] kind: &str,
    #[case] words: &str,
    #[case] said: bool,
) {
    assert_eq!(
        cp7_condition_words(condition, kind)
            .iter()
            .any(|text| text == words),
        said,
        "{words}"
    );
}
