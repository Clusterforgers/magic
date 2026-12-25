//! Goal: mana of one kind spent on a spell and counters distributed among a group no target names are written as printed
//! in every step that counts, a name an object must have in every place that asks for one, and a near miss of each (all
//! mana spent, another kind of source, a permanent's trigger, one counter, two names, flying beside the
//! name) is never written so.
use super::*;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).expect("an ability"))
}

/// A spell with the effects.
fn spell(effects: &str) -> String {
    format!(r#"{{"Spell":{{"effects":[{effects}]}}}}"#)
}

const SNOW: &str = r#"{"ManaSpent":{"of":null,"from":{"supertypes":["Snow"]}}}"#;
const BLACK: &str = r#"{"ManaSpent":{"of":"Black"}}"#;
const YOURS: &str = r#"{"Type":"Creature"},{"ControlledBy":"You"}"#;

#[rstest]
#[case::scry(
    SNOW,
    r#"{"Scry":{"count":N}}"#,
    "Scry X, where X is the amount of {S} spent to cast this spell."
)]
#[case::life(
    SNOW,
    r#"{"GainLife":{"amount":N}}"#,
    "You gain 1 life for each {S} spent to cast this spell."
)]
#[case::life_of_a_color(
    BLACK,
    r#"{"GainLife":{"amount":N}}"#,
    "You gain 1 life for each {B} spent to cast this spell."
)]
#[case::cards(
    SNOW,
    r#"{"Draw":{"count":N}}"#,
    "Draw a card for each {S} spent to cast this spell."
)]
#[case::mana(
    SNOW,
    r#"{"AddMana":{"mana":{"Fixed":["Colorless"]},"times":N}}"#,
    "Add {C} for each {S} spent to cast this spell."
)]
fn mana_of_a_kind_is_counted(#[case] amount: &str, #[case] step: &str, #[case] text: &str) {
    let written = wordings(&spell(&step.replace('N', amount)));
    assert!(written.iter().any(|said| said == text), "{written:?}");
}

#[rstest]
#[case::all_mana(r#"{"Spell":{"effects":[{"GainLife":{"amount":{"ManaSpent":{"of":null}}}}]}}"#)]
#[case::of_treasures(
    r#"{"Spell":{"effects":[{"GainLife":{"amount":{"ManaSpent":{"of":null,"from":{"subtypes":["Treasure"]}}}}}]}}"#
)]
#[case::on_the_permanent_it_became(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"GainLife":{"amount":{"ManaSpent":{"of":null,"from":{"supertypes":["Snow"]}}}}}]}}"#
)]
fn other_mana_is_not_said_so(#[case] json: &str) {
    let written = wordings(json);
    assert!(
        written
            .iter()
            .all(|text| !text.contains(" spent to cast this spell")),
        "{written:?}"
    );
}

/// The step that distributes so many counters of the kind among the group.
fn among(group: &str, counter: &str, count: &str) -> String {
    format!(
        r#"{{"R6702Distribute":{{"among":{{"Each":[{group}]}},"counter":{counter},"count":{count}}}}}"#
    )
}

#[rstest]
#[case::any_number(
    YOURS,
    r#""+1/+1""#,
    "4",
    "Distribute four +1/+1 counters among any number of creatures you control."
)]
#[case::one_two_or_three(
    YOURS,
    r#""+1/+1""#,
    "3",
    "Distribute three +1/+1 counters among one, two, or three creatures you control."
)]
#[case::one_or_two(
    YOURS,
    r#""+1/+1""#,
    "2",
    "Distribute two +1/+1 counters among one or two creatures you control."
)]
#[case::another_kind(
    r#"{"Type":"Creature"},"Tapped",{"ControlledBy":"Opponents"}"#,
    r#"{"Other":"stun"}"#,
    "3",
    "Distribute three stun counters among any number of tapped creatures your opponents control."
)]
#[case::a_kind_of_mana(
    YOURS,
    r#""+1/+1""#,
    SNOW,
    "Distribute X +1/+1 counters among any number of creatures you control, where X is the amount of {S} spent to cast this spell."
)]
#[case::a_count(
    YOURS,
    r#""+1/+1""#,
    r#"{"Count":[{"Type":"Land"},{"ControlledBy":"You"}]}"#,
    "Distribute X +1/+1 counters among any number of creatures you control, where X is the number of lands you control."
)]
fn counters_are_distributed(
    #[case] group: &str,
    #[case] counter: &str,
    #[case] count: &str,
    #[case] text: &str,
) {
    let written = wordings(&spell(&among(group, counter, count)));
    assert!(written.iter().any(|said| said == text), "{written:?}");
}

#[rstest]
#[case::on_each(format!(r#"{{"PutCounters":{{"on":{{"Each":[{YOURS}]}},"counter":"+1/+1","count":3}}}}"#))]
#[case::a_single_counter(among(YOURS, r#""+1/+1""#, "1"))]
fn counters_put_otherwise_are_not_distributed(#[case] effects: String) {
    let written = wordings(&spell(&effects));
    assert!(
        written.iter().all(|text| !text.contains("istribute")),
        "{written:?}"
    );
}

#[test]
fn only_as_many_as_there_are_counters_are_named() {
    let written = wordings(&spell(&among(YOURS, r#""+1/+1""#, "4")));
    assert!(
        written.iter().all(|text| !text.contains("one, two")),
        "{written:?}"
    );
}

/// A trigger as the creature enters, with the steps.
fn enters(rest: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This"],"to":"Battlefield"}}}},{rest}}}}}"#
    )
}

const RAT: &str = r#"{"Named":"Rat King"}"#;

#[rstest]
#[case::each_other(
    enters(&format!(r#""effects":[{{"PutCounters":{{"on":{{"Each":[{YOURS},"Other",{RAT}]}},"counter":"+1/+1"}}}}]"#)),
    "When ~ enters, put a +1/+1 counter on each other creature you control named Rat King."
)]
#[case::cards_in_graveyards(
    spell(&format!(r#"{{"Draw":{{"count":{{"Count":[{RAT},{{"In":"Graveyard"}}]}}}}}}"#)),
    "Draw a card for each card named Rat King in each graveyard."
)]
#[case::cards_in_yours(
    spell(&format!(r#"{{"Draw":{{"count":{{"Count":[{RAT},{{"OwnedBy":"You"}},{{"In":"Graveyard"}}]}}}}}}"#)),
    "Draw a card for each card named Rat King in your graveyard."
)]
#[case::not_named(
    spell(&format!(r#"{{"Destroy":{{"what":{{"Each":[{{"Type":"Creature"}},{{"Not":{RAT}}}]}}}}}}"#)),
    "Destroy all creatures not named Rat King."
)]
#[case::sacrificed(
    format!(r#"{{"Activated":{{"cost":[{{"Mana":"{{B}}"}},{{"Sacrifice":{{"filter":[{{"Type":"Creature"}},{RAT}],"count":6}}}}],"effects":[{{"Draw":{{}}}}]}}}}"#),
    "{B}, Sacrifice six creatures named Rat King: Draw a card."
)]
fn a_name_is_asked_for(#[case] json: String, #[case] text: &str) {
    let written = wordings(&json);
    assert!(written.iter().any(|said| said == text), "{written:?}");
}

/// A condition that asks for a creature of yours of each of the names.
fn of_each(names: &[&str]) -> String {
    let one = |name: &&str| {
        format!(
            r#"{{"Compare":{{"left":{{"Count":[{YOURS},{{"Named":"{name}"}}]}},"op":"Ge","right":1}}}}"#
        )
    };
    let all: Vec<String> = names.iter().map(one).collect();
    format!(r#"{{"All":[{}]}}"#, all.join(","))
}

/// An ability that gains more life under the condition, once each turn or not.
fn more_life(condition: &str, limit: &str) -> String {
    format!(
        r#"{{"Activated":{{"cost":["Tap"],{limit}"effects":[{{"If":{{"condition":{condition},"then":[{{"GainLife":{{"amount":3}}}}],"otherwise":[{{"GainLife":{{"amount":1}}}}]}}}}]}}}}"#
    )
}

#[rstest]
#[case::two(&["Rat King", "Cheese"], "", "{T}: You gain 1 life. If you control creatures named Rat King and Cheese, you gain 3 life instead.")]
#[case::two_once_each_turn(&["Rat King", "Cheese"], r#""limit":"OncePerTurn","#, "{T}: You gain 1 life. If you control creatures named Rat King and Cheese, you gain 3 life instead. Activate only once each turn.")]
fn a_creature_of_each_name_is_asked_for(
    #[case] names: &[&str],
    #[case] limit: &str,
    #[case] text: &str,
) {
    let written = wordings(&more_life(&of_each(names), limit));
    assert!(written.iter().any(|said| said == text), "{written:?}");
}

#[rstest]
#[case::three(&["Rat King", "Cheese", "Cellar"])]
#[case::one(&["Rat King"])]
#[case::the_same_twice(&["Rat King", "Rat King"])]
fn another_number_of_names_is_not_said_as_two(#[case] names: &[&str]) {
    let written = wordings(&more_life(&of_each(names), ""));
    assert!(
        written.iter().all(|text| !text.contains("creatures named")),
        "{written:?}"
    );
}

#[rstest]
#[case::two_names(spell(&format!(
    r#"{{"Destroy":{{"what":{{"Each":[{{"Type":"Creature"}},{RAT}]}}}}}},{{"Destroy":{{"what":{{"Each":[{{"Type":"Artifact"}},{{"Named":"Cheese"}}]}}}}}}"#
)))]
#[case::beside_flying(spell(&format!(
    r#"{{"Destroy":{{"what":{{"Each":[{{"Type":"Creature"}},{RAT},{{"HasKeyword":"Flying"}}]}}}}}}"#
)))]
fn a_name_beside_flying_or_another_is_kept_apart(#[case] json: String) {
    let written = wordings(&json);
    let twice = |text: &String| text.matches("named Rat King").count() > 1;
    assert!(
        !written
            .iter()
            .any(|text| twice(text) || text == "Destroy all creatures named Rat King."),
        "{written:?}"
    );
}

#[rstest]
#[case::of_opponents(r#"{"AttackingPlayerOrPlaneswalker":"Opponents"}"#, true)]
#[case::every(r#""Attacking""#, false)]
#[case::of_yours(r#"{"AttackingPlayerOrPlaneswalker":"You"}"#, false)]
#[case::the_player_alone(r#"{"AttackingPlayer":"Opponents"}"#, false)]
fn attackers_of_opponents_are_named(#[case] pred: &str, #[case] said: bool) {
    let written = wordings(&spell(&format!(
        r#"{{"Continuous":{{"affected":{{"Each":[{{"Type":"Creature"}},{pred}]}},"mods":[{{"ModifyPT":{{"power":2,"toughness":0}}}}],"duration":"UntilEndOfTurn"}}}}"#
    )));
    let text = "Creatures attacking your opponents and/or planeswalkers they control get +2/+0 until end of turn.";
    assert_eq!(written.iter().any(|have| have == text), said, "{written:?}");
}

#[test]
fn your_graveyard_and_each_graveyard_are_told_apart() {
    let count = |owner: &str| {
        wordings(&spell(&format!(
            r#"{{"Draw":{{"count":{{"Count":[{RAT},{owner}{{"In":"Graveyard"}}]}}}}}}"#
        )))
    };
    let (every, yours) = (count(""), count(r#"{"OwnedBy":"You"},"#));
    assert!(
        every.iter().all(|text| !text.contains("your graveyard")),
        "{every:?}"
    );
    assert!(
        yours.iter().all(|text| !text.contains("each graveyard")),
        "{yours:?}"
    );
}

#[test]
fn more_mana_instead_is_said_with_the_word_first_or_last() {
    let written = wordings(
        r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Instead":{"base":{"Fixed":["Colorless"]},"when":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Ge","right":1}},"instead":{"AnyColor":1}}}}}]}}"#,
    );
    for text in [
        "{T}: Add {C}. If you control a creature, add one mana of any color instead.",
        "{T}: Add {C}. If you control a creature, instead add one mana of any color.",
    ] {
        assert!(written.iter().any(|said| said == text), "{written:?}");
    }
}

/// An ability only a stand-in words is told from one another writer words too, which a different text accuses.
#[rstest]
#[case::snow_spent(&spell(&format!(r#"{{"Scry":{{"count":{SNOW}}}}}"#)), true)]
#[case::named_spell(r#"{"Spell":{"effects":[{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"Named":"Bear"}]}}}]}}"#, true)]
#[case::plain_spell(
    r#"{"Spell":{"effects":[{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}]}}"#,
    false
)]
#[case::plain_scry(r#"{"Spell":{"effects":[{"Scry":{"count":2}}]}}"#, false)]
#[case::more_mana(
    r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Instead":{"base":{"Fixed":["Colorless"]},"when":"YourTurn","instead":{"AnyColor":1}}}}}]}}"#,
    false
)]
fn an_ability_worded_by_stand_ins_alone_is_known(#[case] json: &str, #[case] alone: bool) {
    let ability: Ability = serde_json::from_str(json).expect("an ability");
    assert_eq!(
        crate::compile::clread14_alone(&ability),
        alone,
        "{:?}",
        wordings(json)
    );
}
