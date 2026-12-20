//! Goal: a trigger that makes the card itself a creature or an enchantment for good reads back as printed ("if this permanent is an enchantment, it becomes a 5/5 Treefolk creature", keywords and a quoted ability after "with", a size of the spell that triggered it, "it becomes an enchantment"); a creature type added beside the card's other types, another duration, another object or a size in other words never does.
use rstest::rstest;

use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn bl1_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

/// A trigger of the Opal and Hidden cycles: an event, "if this permanent is an enchantment", and the animation.
fn opal(when: &str, mods: &str, duration: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{when},"if":{{"Compare":{{"left":{{"Count":["This",{{"Type":"Enchantment"}}]}},"op":"Ge","right":1}}}},"effects":[{{"Continuous":{{"affected":"This","mods":{mods},"duration":"{duration}"}}}}]}}}}"#
    )
}

const CREATURE_CAST: &str = r#"{"SpellCast":{"what":[{"Type":"Creature"}],"by":"Opponents"}}"#;
const ANY_CAST: &str = r#"{"SpellCast":{"by":"Opponents"}}"#;
const ENCHANTMENT_CAST: &str =
    r#"{"SpellCast":{"what":[{"Type":"Enchantment"}],"by":"Opponents"}}"#;
const OPPONENT_LAND: &str =
    r#"{"Did":{"action":"PlayedLand","what":[{"Type":"Land"},{"ControlledBy":"Opponents"}]}}"#;
const CREATURE_DIES: &str = r#"{"ZoneChange":{"what":[{"Type":"Creature"},{"OwnedBy":"Opponents"}],"from":"Battlefield","to":"Graveyard"}}"#;

const TREEFOLK: &str = r#"[{"SetPT":{"power":5,"toughness":5}},{"SetCreatureTypes":["Treefolk"]},{"SetTypes":["Creature"]}]"#;
const SOLDIER: &str = r#"[{"SetPT":{"power":2,"toughness":2}},{"SetCreatureTypes":["Soldier"]},{"SetTypes":["Creature"]}]"#;
const ANGEL: &str = r#"[{"SetPT":{"power":5,"toughness":5}},{"SetCreatureTypes":["Angel"]},{"SetTypes":["Creature"]},{"AddKeyword":"Flying"},{"AddKeyword":"Vigilance"}]"#;
const GARGOYLE: &str = r#"[{"SetPT":{"power":3,"toughness":4}},{"SetCreatureTypes":["Gargoyle"]},{"SetTypes":["Creature"]},{"AddKeyword":"Flying"},{"AddKeyword":{"Protection":[{"Color":"Red"}]}}]"#;
const ELK_BEAST: &str = r#"[{"SetPT":{"power":3,"toughness":2}},{"SetCreatureTypes":["Elk","Beast"]},{"SetTypes":["Creature"]}]"#;
const IMP: &str = r#"[{"SetPT":{"power":3,"toughness":2}},{"SetCreatureTypes":["Phyrexian","Imp"]},{"SetTypes":["Creature"]},{"AddKeyword":"Flying"}]"#;
const ILLUSION: &str = r#"[{"SetPT":{"power":{"Stat":{"of":"Triggering","stat":"ManaValue"}},"toughness":{"Stat":{"of":"Triggering","stat":"ManaValue"}}}},{"SetCreatureTypes":["Illusion"]},{"SetTypes":["Creature"]}]"#;
const ADDED_BEAST: &str =
    r#"[{"AddType":"Creature"},{"SetPT":{"power":4,"toughness":4}},{"AddSubtype":"Beast"}]"#;
const KEEPS_ENCHANTMENT: &str = r#"[{"SetPT":{"power":2,"toughness":2}},{"SetCreatureTypes":["Soldier"]},{"SetTypes":["Enchantment","Creature"]}]"#;
const NO_TYPE: &str =
    r#"[{"SetPT":{"power":2,"toughness":2}},{"SetCreatureTypes":[]},{"SetTypes":["Creature"]}]"#;

#[rstest]
#[case::hidden_ancients(
    opal(ENCHANTMENT_CAST, TREEFOLK, "Forever"),
    "When an opponent casts an enchantment spell, if this permanent is an enchantment, it becomes a 5/5 Treefolk creature."
)]
#[case::opal_caryatid(
    opal(CREATURE_CAST, SOLDIER, "Forever"),
    "When an opponent casts a creature spell, if this permanent is an enchantment, it becomes a 2/2 Soldier creature."
)]
#[case::opal_archangel(
    opal(CREATURE_CAST, ANGEL, "Forever"),
    "When an opponent casts a creature spell, if this permanent is an enchantment, it becomes a 5/5 Angel creature with flying and vigilance."
)]
#[case::opal_guardian(
    opal(CREATURE_CAST, GARGOYLE, "Forever"),
    "When an opponent casts a creature spell, if this permanent is an enchantment, this enchantment becomes a 3/4 Gargoyle creature with flying and protection from red."
)]
#[case::hidden_stag(
    opal(OPPONENT_LAND, ELK_BEAST, "Forever"),
    "Whenever an opponent plays a land, if this permanent is an enchantment, it becomes a 3/2 Elk Beast creature."
)]
#[case::lurking_skirge(
    opal(CREATURE_DIES, IMP, "Forever"),
    "When a creature is put into an opponent's graveyard from the battlefield, if this permanent is an enchantment, it becomes a 3/2 Phyrexian Imp creature with flying."
)]
#[case::veiled_sentry(
    opal(ANY_CAST, ILLUSION, "Forever"),
    "When an opponent casts a spell, if this permanent is an enchantment, it becomes an Illusion creature with power and toughness each equal to that spell's mana value."
)]
fn bl1_an_enchantment_that_becomes_a_creature_reads_back(
    #[case] json: String,
    #[case] clause: &str,
) {
    assert!(
        bl1_written(&json, clause),
        "{clause}: {:?}",
        written_variants(&ability(&json))
    );
}

#[test]
fn bl1_a_creature_that_becomes_an_enchantment_again_reads_back() {
    let json = r#"{"Triggered":{"when":{"Did":{"action":"PlayedLand","what":[{"Type":"Land"},{"ControlledBy":"You"}]}},"if":{"Compare":{"left":{"Count":["This",{"Type":"Creature"}]},"op":"Ge","right":1}},"effects":[{"Continuous":{"affected":"This","mods":[{"SetCreatureTypes":[]},{"SetTypes":["Enchantment"]}],"duration":"Forever"}}]}}"#;
    let clause =
        "Whenever you play a land, if this permanent is a creature, it becomes an enchantment.";
    assert!(
        bl1_written(json, clause),
        "{:?}",
        written_variants(&ability(json))
    );
}

#[rstest]
// A creature type added beside the others keeps the enchantment type: the card prints no such thing.
#[case::added_type(
    opal(CREATURE_CAST, ADDED_BEAST, "Forever"),
    "When an opponent casts a creature spell, if this permanent is an enchantment, it becomes a 4/4 Beast creature."
)]
#[case::keeps_its_enchantment_type(
    opal(CREATURE_CAST, KEEPS_ENCHANTMENT, "Forever"),
    "When an opponent casts a creature spell, if this permanent is an enchantment, it becomes a 2/2 Soldier creature."
)]
#[case::until_end_of_turn(
    opal(CREATURE_CAST, SOLDIER, "UntilEndOfTurn"),
    "When an opponent casts a creature spell, if this permanent is an enchantment, it becomes a 2/2 Soldier creature."
)]
#[case::no_creature_type(
    opal(CREATURE_CAST, NO_TYPE, "Forever"),
    "When an opponent casts a creature spell, if this permanent is an enchantment, it becomes a 2/2 creature."
)]
#[case::another_size(
    opal(CREATURE_CAST, SOLDIER, "Forever"),
    "When an opponent casts a creature spell, if this permanent is an enchantment, it becomes a 3/3 Soldier creature."
)]
#[case::another_type(
    opal(CREATURE_CAST, SOLDIER, "Forever"),
    "When an opponent casts a creature spell, if this permanent is an enchantment, it becomes a 2/2 Knight creature."
)]
#[case::another_event(
    opal(ANY_CAST, SOLDIER, "Forever"),
    "When an opponent casts a creature spell, if this permanent is an enchantment, it becomes a 2/2 Soldier creature."
)]
fn bl1_a_near_miss_animation_never_reads_back(#[case] json: String, #[case] clause: &str) {
    assert!(!bl1_written(&json, clause), "{clause}");
}

#[test]
fn bl1_another_object_that_becomes_a_creature_is_not_the_card() {
    let json = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Type":"Creature"}],"by":"Opponents"}},"targets":[{"what":{"Object":[{"Type":"Enchantment"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetPT":{"power":2,"toughness":2}},{"SetCreatureTypes":["Soldier"]},{"SetTypes":["Creature"]}],"duration":"Forever"}}]}}"#;
    let clause = "When an opponent casts a creature spell, it becomes a 2/2 Soldier creature.";
    assert!(!bl1_written(json, clause));
}
