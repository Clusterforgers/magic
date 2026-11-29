//! Goal: "enters from anywhere other than a graveyard or exile", a die named by its faces ("roll a 20-sided die"), "creatures named ~" in a count, "9 or fewer" in digits and an intervening "if" of two conditions joined by "and" read into the DSL and write back as the same text, the card's own name shared is also written "with the same name as it" and "~ and each other creature with the same name as it", and the near misses stay unread or read as something else.
use super::*;

const WHEN: &str = r#"{"ZoneChangeExcept":{"what":["This"],"except":"Graveyard","nor":"Exile","to":"Battlefield"}}"#;
const ENTERS: &str = r#"{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#;
const ON: &str = r#"{"Matches":{"subject":"This","selector":[{"In":"Battlefield"}]}}"#;
const FEW_NAMED: &str = r#"{"Compare":{"left":{"Count":[{"Type":"Creature"},{"SharesName":"This"},{"ControlledBy":"You"}]},"op":"Le","right":9}}"#;
const DRAW: &str = r#"[{"Draw":{}}]"#;

fn triggered(when: &str, condition: Option<&str>, effects: &str) -> String {
    let condition = condition.map_or_else(String::new, |held| format!(r#","if":{held}"#));
    format!(r#"{{"Triggered":{{"when":{when}{condition},"effects":{effects}}}}}"#)
}

fn roll(sides: u32) -> String {
    format!(r#"[{{"RollDice":{{"sides":{sides},"results":[]}}}}]"#)
}

#[rstest]
#[case::elsewhere_than_a_graveyard_or_exile(
    "When ~ enters from anywhere other than a graveyard or exile, draw a card.",
    triggered(WHEN, None, DRAW)
)]
#[case::a_die_named_by_its_number_of_faces(
    "When ~ enters, roll a 20-sided die.",
    triggered(ENTERS, None, &roll(20))
)]
#[case::a_six_sided_die(
    "When ~ enters, roll a six-sided die.",
    triggered(ENTERS, None, &roll(6))
)]
#[case::creatures_named_like_the_card(
    "When ~ enters, if you control nine or fewer creatures named ~, draw a card.",
    triggered(ENTERS, Some(FEW_NAMED), DRAW)
)]
#[case::a_count_in_digits(
    "When ~ enters, if you control 9 or fewer creatures named ~, draw a card.",
    triggered(ENTERS, Some(FEW_NAMED), DRAW)
)]
#[case::two_conditions_joined_by_and(
    "When ~ enters, if it's on the battlefield and you control 9 or fewer creatures named ~, draw a card.",
    triggered(ENTERS, Some(&format!(r#"{{"All":[{ON},{FEW_NAMED}]}}"#)), DRAW)
)]
#[case::the_whole_head_of_the_goblin(
    "When ~ enters from anywhere other than a graveyard or exile, if it's on the battlefield and you control 9 or fewer creatures named ~, roll a 20-sided die.",
    triggered(WHEN, Some(&format!(r#"{{"All":[{ON},{FEW_NAMED}]}}"#)), &roll(20))
)]
fn reads_and_writes_back(#[case] text: &str, #[case] json: String) {
    reads_as(text, ClauseKind::Triggered, false, &json);
}

#[rstest]
#[case::exile_first("When ~ enters from anywhere other than exile or a graveyard, draw a card.")]
#[case::a_zone_left_out("When ~ enters from anywhere other than a graveyard or, draw a card.")]
#[case::a_die_of_one_face("When ~ enters, roll a 1-sided die.")]
#[case::dice_for_a_die("When ~ enters, roll a 20-sided dice.")]
#[case::two_dice_named_by_faces("When ~ enters, roll two 20-sided die.")]
#[case::or_for_and(
    "When ~ enters, if it's on the battlefield or you control 9 or fewer creatures named ~, draw a card."
)]
#[case::a_second_part_that_is_no_condition(
    "When ~ enters, if it's on the battlefield and a creature, draw a card."
)]
#[case::named_another_card(
    "When ~ enters, if you control 9 or fewer creatures named Goblin, draw a card."
)]
fn near_misses_stay_unread(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Triggered, false), None, "{text}");
}

const PUMP: &str = r#"{"Activated":{"cost":"{1}","effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"SharesName":"This"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}}]}}"#;

#[rstest]
#[case::the_card_and_each_other_one(
    "{1}: This creature and each other creature with the same name as it get +1/+1 until end of turn.",
    true
)]
#[case::the_same_name_as_this_creature(
    "{1}: Creatures with the same name as this creature get +1/+1 until end of turn.",
    true
)]
#[case::not_another_name(
    "{1}: This creature and each other creature with the same name as that creature get +1/+1 until end of turn.",
    false
)]
fn the_cards_own_name_shared_is_written_as_cards_print_it(
    #[case] text: &str,
    #[case] expected: bool,
) {
    let written = super::super::render::written_variants(&ability(PUMP));
    assert_eq!(
        written.iter().any(|said| same_text(said, text)),
        expected,
        "{written:?}"
    );
}

#[test]
fn a_graveyard_alone_is_another_event() {
    let read = clause(
        "When ~ enters from anywhere other than a graveyard, draw a card.",
        ClauseKind::Triggered,
        false,
    );
    assert_ne!(read, Some(ability(&triggered(WHEN, None, DRAW))));
}

#[test]
fn not_named_still_reads_as_the_other_names() {
    let read = golden(
        "Destroy target creature not named ~.",
        ClauseKind::Spell,
        false,
    );
    let json = serde_json::to_string(&read).unwrap_or_default();
    assert!(json.contains(r#"{"Not":{"SharesName":"This"}}"#), "{json}");
}
