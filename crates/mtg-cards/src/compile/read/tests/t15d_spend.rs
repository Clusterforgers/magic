//! Goal: mana that keeps its spell from being countered, the abilities of one kind of source, "and" lists of spells and a counted mana symbol read as the uses the card means (a kind without "source" names permanents, CR 109.2) and write back as the same text.
use rstest::rstest;

use super::*;
use crate::effect::Effect;
use crate::effect::Produce;

/// The JSON of a tap ability that adds the mana with the uses.
fn tap(mana: &str, only: &str) -> String {
    format!(
        r#"{{"Activated":{{"cost":["Tap"],"effects":[{{"AddMana":{{"mana":{mana},"only":{only}}}}}]}}}}"#
    )
}

#[rstest]
#[case::cavern_of_souls(
    "{T}: Add one mana of any color. Spend this mana only to cast a creature spell of the chosen type, and that spell can't be countered.",
    &tap(r#"{"AnyColor":1}"#, r#"[{"Spell":{"types":["Creature"],"chosen_type":true}},{"Uncounterable":{"types":["Creature"],"chosen_type":true}}]"#)
)]
#[case::delighted_halfling(
    "{T}: Add one mana of any color. Spend this mana only to cast a legendary spell, and that spell can't be countered.",
    &tap(r#"{"AnyColor":1}"#, r#"[{"Spell":{"supertypes":["Legendary"]}},{"Uncounterable":{"supertypes":["Legendary"]}}]"#)
)]
#[case::boseiju_rider_alone(
    "{T}: Add {C}. If that mana is spent on an instant or sorcery spell, that spell can't be countered.",
    &tap(r#"{"Fixed":["Colorless"]}"#, r#"[{"Uncounterable":{"types":["Instant","Sorcery"]}}]"#)
)]
#[case::sunken_citadel_any_zone(
    "{T}: Add {U}{U}. Spend this mana only to activate abilities of land sources.",
    &tap(r#"{"Fixed":["Blue","Blue"]}"#, r#"[{"Ability":{"types":["Land"]}}]"#)
)]
#[case::shang_chi_any_zone(
    "{T}: Add {R}{R}. Spend this mana only to activate abilities of creature sources.",
    &tap(r#"{"Fixed":["Red","Red"]}"#, r#"[{"Ability":{"types":["Creature"]}}]"#)
)]
#[case::abilities_of_permanents_alone(
    "{T}: Add {U}{U}. Spend this mana only to activate abilities of artifacts.",
    &tap(r#"{"Fixed":["Blue","Blue"]}"#, r#"[{"Ability":{"types":["Artifact"],"facts":["OnBattlefield"]}}]"#)
)]
#[case::castle_garenbrig_permanents(
    "{T}: Add {G}{G}. Spend this mana only to cast creature spells or activate abilities of creatures.",
    &tap(r#"{"Fixed":["Green","Green"]}"#, r#"[{"Spell":{"types":["Creature"]}},{"Ability":{"types":["Creature"],"facts":["OnBattlefield"]}}]"#)
)]
#[case::flamebraider_any_zone(
    "{T}: Add {R}{R}. Spend this mana only to cast Elemental spells or activate abilities of Elemental sources.",
    &tap(r#"{"Fixed":["Red","Red"]}"#, r#"[{"Spell":{"subtypes":["Elemental"]}},{"Ability":{"subtypes":["Elemental"]}}]"#)
)]
#[case::eldrazi_temple(
    "{T}: Add {C}{C}. Spend this mana only to cast colorless Eldrazi spells or activate abilities of colorless Eldrazi.",
    &tap(r#"{"Fixed":["Colorless","Colorless"]}"#, r#"[{"Spell":{"subtypes":["Eldrazi"],"facts":["Colorless"]}},{"Ability":{"subtypes":["Eldrazi"],"facts":["Colorless","OnBattlefield"]}}]"#)
)]
#[case::myr_reservoir(
    "{T}: Add {C}{C}. Spend this mana only to cast Myr spells or activate abilities of Myr.",
    &tap(r#"{"Fixed":["Colorless","Colorless"]}"#, r#"[{"Spell":{"subtypes":["Myr"]}},{"Ability":{"subtypes":["Myr"],"facts":["OnBattlefield"]}}]"#)
)]
#[case::tablet_of_discovery(
    "{T}: Add {R}{R}. Spend this mana only to cast instant and sorcery spells.",
    &tap(r#"{"Fixed":["Red","Red"]}"#, r#"[{"Spell":{"types":["Instant","Sorcery"]}}]"#)
)]
#[case::fili_and_kili(
    "{T}: Add {R}{R}. Spend this mana only to cast Dwarf, Equipment, and Saga spells.",
    &tap(r#"{"Fixed":["Red","Red"]}"#, r#"[{"Spell":{"subtypes":["Dwarf","Equipment","Saga"]}}]"#)
)]
fn mana_uses_read_as_the_card_means_them(#[case] text: &str, #[case] json: &str) {
    reads_as(text, ClauseKind::Activated, false, json);
}

#[rstest]
#[case::six("{2}{G}{G}, {T}: Add six {G}.", 6)]
#[case::seven("{T}: Add seven {R}.", 7)]
fn a_counted_symbol_is_that_many_symbols(#[case] text: &str, #[case] count: usize) {
    let Ability::Activated { effects, .. } = golden(text, ClauseKind::Activated, false) else {
        panic!("{text}: not an activated ability");
    };
    let [
        Effect::AddMana {
            mana: Produce::Fixed(list),
            ..
        },
    ] = effects.as_slice()
    else {
        panic!("{text}: {effects:?}");
    };
    assert_eq!(list.len(), count, "{text}");
    assert!(list.windows(2).all(|pair| pair[0] == pair[1]), "{text}");
}

#[rstest]
#[case::can_be_countered(
    "{T}: Add {C}. Spend this mana only to cast a creature spell, and that spell can be countered."
)]
#[case::rider_on_another_spell(
    "{T}: Add {C}. Spend this mana only to cast creature spells or artifact spells, and that spell can't be countered."
)]
#[case::rider_for_a_copy(
    "{T}: Add {C}. If that mana is spent on an instant spell, copy that spell."
)]
#[case::abilities_of_another_kind(
    "{T}: Add {C}{C}. Spend this mana only to cast Myr spells or activate abilities of Elves."
)]
#[case::colorless_on_one_side(
    "{T}: Add {C}{C}. Spend this mana only to cast Eldrazi spells or activate abilities of colorless Eldrazi."
)]
#[case::four_symbols_counted("{T}: Add four {G}.")]
#[case::two_kinds_of_source(
    "{T}: Add {C}. Spend this mana only to activate abilities of artifact and creature sources."
)]
fn a_near_miss_stays_unread(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Activated, false), None, "{text}");
}

#[rstest]
#[case::battlefield_for_any_zone(
    &tap(r#"{"Fixed":["Red","Red"]}"#, r#"[{"Spell":{"types":["Creature"]}},{"Ability":{"types":["Creature"],"facts":["OnBattlefield"]}}]"#),
    "{T}: Add {R}{R}. Spend this mana only to cast creature spells or activate abilities of creature sources."
)]
#[case::any_zone_for_battlefield(
    &tap(r#"{"Fixed":["Red","Red"]}"#, r#"[{"Spell":{"types":["Creature"]}},{"Ability":{"types":["Creature"]}}]"#),
    "{T}: Add {R}{R}. Spend this mana only to cast creature spells or activate abilities of creatures."
)]
#[case::an_ability_of_a_source_for_battlefield(
    &tap(r#"{"Fixed":["Red","Red"]}"#, r#"[{"Spell":{"subtypes":["Elf"]}},{"Ability":{"subtypes":["Elf"],"facts":["OnBattlefield"]}}]"#),
    "{T}: Add {R}{R}. Spend this mana only to cast an Elf spell or activate an ability of an Elf source."
)]
#[case::uncounterable_without_the_restriction(
    &tap(r#"{"AnyColor":1}"#, r#"[{"Uncounterable":{"supertypes":["Legendary"]}}]"#),
    "{T}: Add one mana of any color. Spend this mana only to cast a legendary spell, and that spell can't be countered."
)]
fn another_zone_or_rider_is_not_the_text(#[case] json: &str, #[case] text: &str) {
    let written = render_variants(&ability(json));
    assert!(
        !written.iter().any(|one| same_text(one, text)),
        "{text}: {written:?}"
    );
}

#[test]
fn an_amount_of_mana_keeps_the_sentence_of_its_uses_after_it() {
    let slobad = r#"{"Activated":{"cost":["Tap",{"Sacrifice":{"filter":[{"Type":"Artifact"}]}}],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]},"times":{"Stat":{"of":"Paid","stat":"ManaValue"}},"only":[{"Spell":{"types":["Artifact"]}},{"Ability":{"types":["Artifact"],"facts":["OnBattlefield"]}}]}}]}}"#;
    let text = "{T}, Sacrifice an artifact: Add an amount of {R} equal to the sacrificed artifact's mana value. Spend this mana only to cast artifact spells or activate abilities of artifacts.";
    let written = written_variants(&ability(slobad));
    assert!(
        written.iter().any(|one| same_text(one, text)),
        "{written:?}"
    );
}
