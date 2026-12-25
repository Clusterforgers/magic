//! Goal: a group made of groups in an event, a step, an entering replacement or a cost change is written in each group's
//! own words, the shared words once; and words that could be read as another group (a modifier of one group that would
//! reach its neighbor, one quality less, another player, another event) are never written for it.
use rstest::rstest;

use super::*;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).expect("an ability"))
}

/// The groups held together, as the translator writes A and B.
fn both(parts: &str) -> String {
    let parts: Vec<String> = parts
        .split(';')
        .map(|part| format!(r#"{{"Not":{part}}}"#))
        .collect();
    format!(r#"{{"Not":{{"AnyOf":[{}]}}}}"#, parts.join(","))
}

/// A card drawn when an object of the union does `event`, its other fields `rest`.
fn event(name: &str, field: &str, union: &str, rest: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"{name}":{{"{field}":[{{"AnyOf":[{union}]}}]{rest}}}}},"effects":[{{"Draw":{{}}}}]}}}}"#
    )
}

/// The damage to each object of the union.
fn damage(union: &str) -> String {
    format!(
        r#"{{"Spell":{{"effects":[{{"DealDamage":{{"to":{{"Each":[{{"AnyOf":[{union}]}}]}},"amount":2}}}}]}}}}"#
    )
}

const YOURS: &str = r#"{"ControlledBy":"You"}"#;
const CREATURE: &str = r#"{"Type":"Creature"}"#;
const LAND: &str = r#"{"Type":"Land"}"#;
const ENCHANTED: &str = r#"{"HasAttached":[{"Subtype":"Aura"}]}"#;
const GROUNDED: &str = r#"{"Not":{"HasKeyword":"Flying"}}"#;
const TO_A_PLAYER: &str = r#","to":"EachPlayer","combat":true"#;

#[rstest]
#[case::card_or_other(
    event("DealsDamage", "source", &format!(r#""This",{}"#, both(&[CREATURE, ENCHANTED, YOURS].join(";"))), TO_A_PLAYER),
    &["Whenever ~ or an enchanted creature you control deals combat damage to a player, draw a card."],
    &[
        "Whenever ~ or a creature you control deals combat damage to a player, draw a card.",
        "Whenever ~ or an enchanted creature deals combat damage to a player, draw a card.",
        "Whenever ~ or an enchanted creature an opponent controls deals combat damage to a player, draw a card.",
        "Whenever an enchanted creature you control deals combat damage to a player, draw a card.",
        "Whenever ~ or an enchanted creature you control attacks, draw a card.",
    ]
)]
#[case::kinds_of_a_spell(
    event("SpellCast", "what", &format!(r#"{{"Subtype":"Pegasus"}},{{"Subtype":"Unicorn"}},{}"#, both(&[CREATURE, r#"{"Subtype":"Horse"}"#].join(";"))), r#","by":"You""#),
    &["Whenever you cast a Pegasus, Unicorn, or Horse creature spell, draw a card."],
    &[
        "Whenever you cast a Pegasus or Horse creature spell, draw a card.",
        "Whenever a player casts a Pegasus, Unicorn, or Horse creature spell, draw a card.",
    ]
)]
#[case::each_and_each(
    damage(&format!(r#"{},{{"Type":"Planeswalker"}}"#, both(&[CREATURE, GROUNDED].join(";")))),
    &["~ deals 2 damage to each creature without flying and each planeswalker."],
    &[
        "~ deals 2 damage to each creature and each planeswalker.",
        "~ deals 2 damage to each planeswalker and creature without flying.",
    ]
)]
#[case::modifier_of_the_last_group(
    damage(&format!("{CREATURE},{}", both(&[LAND, YOURS].join(";")))),
    &["~ deals 2 damage to each creature and each land you control."],
    &[
        "~ deals 2 damage to each creature and land you control.",
        "~ deals 2 damage to each creature or land you control.",
    ]
)]
#[case::colors_of_a_group(
    r#"{"Spell":{"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"},{"AnyOf":[{"Color":"White"},{"Color":"Blue"}]}]},"amount":1}}]}}"#.to_owned(),
    &["~ deals 1 damage to each white and/or blue creature."],
    &[
        "~ deals 1 damage to each white and blue creature.",
        "~ deals 1 damage to each white creature.",
        "~ deals 1 damage to each creature.",
    ]
)]
#[case::enters_tapped(
    format!(r#"{{"Replacement":{{"when":{{"Enters":{{"what":[{{"AnyOf":[{CREATURE},{}]}},{{"ControlledBy":"Opponents"}}]}}}},"by":"Tapped"}}}}"#, both(&[LAND, r#"{"Not":{"Supertype":"Basic"}}"#].join(";"))),
    &["Creatures and nonbasic lands your opponents control enter tapped."],
    &[
        "Creatures and lands your opponents control enter tapped.",
        "Creatures and nonbasic lands you control enter tapped.",
        "Nonbasic creatures and lands your opponents control enter tapped.",
    ]
)]
#[case::a_word_of_the_first_alone(
    r#"{"Spell":{"effects":[{"Search":{"filter":[{"Supertype":"Basic"},{"AnyOf":[{"Type":"Land"},{"Subtype":"Planet"}]}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":"Hand"}},{"Shuffle":{}}]}}"#.to_owned(),
    &[],
    &[
        "Search your library for a basic land card or Planet card, put it into your hand, then shuffle.",
        "Search your library for a basic land card or Planet card, put that card into your hand, then shuffle.",
        "Search your library for a basic land card or Planet card, put that card into your hand. Shuffle.",
    ]
)]
#[case::spells_cost_more(
    r#"{"CostModifier":{"applies_to":["Spell",{"Type":"Creature"},{"AnyOf":[{"Color":"Red"},{"Color":"Green"}]}],"change":"Increase","mana":"{1}"}}"#.to_owned(),
    &["Red creature spells and green creature spells cost {1} more to cast."],
    &[
        "Red and green creature spells cost {1} more to cast.",
        "Red creature spells and green spells cost {1} more to cast.",
        "Red creature spells and green creature spells cost {1} less to cast.",
    ]
)]
fn a_union_is_said_in_each_groups_words(
    #[case] json: String,
    #[case] printed: &[&str],
    #[case] refused: &[&str],
) {
    let written = wordings(&json);
    for text in printed {
        assert!(written.iter().any(|w| w == text), "{text}\n{written:#?}");
    }
    for text in refused {
        assert!(!written.iter().any(|w| w == text), "{text}\n{written:#?}");
    }
}
