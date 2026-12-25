//! Goal: a ban on spells and a ban on abilities one sentence prints are written as that sentence for each player, time
//! and kind of ability, and a near miss (another player, another time, no time, mana abilities banned or left open
//! against the text, spells of one type, the two in the other order) is never written so.
use super::*;

const CAST: &str = r#"{"Cast":{}}"#;
const OPEN_MANA: &str = r#"{"ActivateKind":{"kind":"Any"}}"#;
const EVERY: &str = r#"{"ActivateKind":{"kind":"Every"}}"#;
const OF_TYPES: &str = r#"{"ActivateKind":{"kind":"Every","sources":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"},{"Type":"Enchantment"}]}]}}"#;
const OF_TYPES_OPEN: &str = r#"{"ActivateKind":{"kind":"Any","sources":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"},{"Type":"Enchantment"}]}]}}"#;

const COMBAT: &str =
    "During combat, players can't cast spells or activate abilities that aren't mana abilities.";
const TURN: &str = "During your turn, your opponents can't cast spells or activate abilities of artifacts, creatures, or enchantments.";

/// The prohibition as an ability.
fn ban(action: &str, who: &str, when: &str) -> Ability {
    let condition = if when.is_empty() {
        String::new()
    } else {
        format!(r#","condition":"{when}""#)
    };
    let json = format!(
        r#"{{"Rule":{{"rule":{{"Cant":{{"who":"{who}","action":{action}}}}}{condition}}}}}"#
    );
    serde_json::from_str(&json).unwrap_or_else(|e| panic!("{json}: {e}"))
}

#[rstest]
#[case::combat("EachPlayer", "InCombat", OPEN_MANA, COMBAT)]
#[case::your_turn("Opponents", "YourTurn", OF_TYPES, TURN)]
#[case::every_ability(
    "Opponents",
    "YourTurn",
    EVERY,
    "During your turn, your opponents can't cast spells or activate abilities."
)]
fn clread17_two_bans_are_one_sentence(
    #[case] who: &str,
    #[case] when: &str,
    #[case] action: &str,
    #[case] text: &str,
) {
    let found =
        crate::compile::read::static_pairs::texts(&ban(CAST, who, when), &ban(action, who, when));
    assert_eq!(found, [text]);
}

#[rstest]
#[case::mana_banned(
    ban(CAST, "EachPlayer", "InCombat"),
    ban(EVERY, "EachPlayer", "InCombat"),
    COMBAT
)]
#[case::another_player(
    ban(CAST, "EachPlayer", "InCombat"),
    ban(OPEN_MANA, "Opponents", "InCombat"),
    COMBAT
)]
#[case::another_time(
    ban(CAST, "EachPlayer", "InCombat"),
    ban(OPEN_MANA, "EachPlayer", "YourTurn"),
    COMBAT
)]
#[case::always(ban(CAST, "EachPlayer", ""), ban(OPEN_MANA, "EachPlayer", ""), COMBAT)]
#[case::the_other_order(
    ban(OPEN_MANA, "EachPlayer", "InCombat"),
    ban(CAST, "EachPlayer", "InCombat"),
    COMBAT
)]
#[case::creature_spells(
    ban(
        r#"{"Cast":{"filter":[{"Type":"Creature"}]}}"#,
        "EachPlayer",
        "InCombat"
    ),
    ban(OPEN_MANA, "EachPlayer", "InCombat"),
    COMBAT
)]
#[case::mana_open(
    ban(CAST, "Opponents", "YourTurn"),
    ban(OF_TYPES_OPEN, "Opponents", "YourTurn"),
    TURN
)]
fn clread17_near_bans_are_not_written_so(
    #[case] first: Ability,
    #[case] second: Ability,
    #[case] text: &str,
) {
    let found = crate::compile::read::static_pairs::texts(&first, &second);
    assert!(!found.iter().any(|written| written == text), "{found:?}");
}

/// Each kind of spell is said by its own word and by no other; a kind with more to it has no words.
#[rstest]
#[case::instant(r#"[{"Type":"Instant"}]"#, Some("instant"))]
#[case::sorcery(r#"[{"Type":"Sorcery"}]"#, Some("sorcery"))]
#[case::creature(r#"[{"Type":"Creature"}]"#, Some("creature"))]
#[case::not_a_creature(r#"[{"Not":{"Type":"Creature"}}]"#, None)]
#[case::a_red_instant(r#"[{"Type":"Instant"},{"Color":"Red"}]"#, None)]
#[case::from_a_graveyard(r#"[{"In":"Graveyard"}]"#, None)]
fn the_kind_of_spell_is_said(#[case] filter: &str, #[case] word: Option<&str>) {
    let cast = format!(r#"{{"Cast":{{"filter":{filter}}}}}"#);
    let found = crate::compile::read::static_pairs::texts(
        &ban(&cast, "EachPlayer", "InCombat"),
        &ban(OPEN_MANA, "EachPlayer", "InCombat"),
    );
    let text = word.map(|word| COMBAT.replace("cast spells", &format!("cast {word} spells")));
    assert_eq!(found, text.into_iter().collect::<Vec<_>>());
}
