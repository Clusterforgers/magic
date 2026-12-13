//! Goal: the activation conditions (gn1m) and cost parts (r2e) of activated abilities read into the DSL and write back as
//! the cards print them: "this card is suspended" in exile, a Desert card in your graveyard, the enchanted creature tapped
//! while white and untapped, lands with the same name, discarding the card from the hand, the top card of your graveyard
//! and life paid for each counter; a near miss stays unread.
use rstest::rstest;

use super::*;

fn reads(json: &str, clause: &str) -> bool {
    let written = written_variants(&ability(json));
    written.iter().any(|wording| same_text(wording, clause))
}

const WALL: &str = r#"{"Activated":{"cost":["Tap"],"condition":{"Any":[{"Compare":{"left":{"Count":[{"Subtype":"Desert"},{"ControlledBy":"You"}]},"op":"Ge","right":1}},{"Compare":{"left":{"Count":[{"Subtype":"Desert"},{"OwnedBy":"You"},{"In":"Graveyard"}]},"op":"Ge","right":1}}]},"targets":[{"what":{"Either":["Player",{"Object":[{"Type":"Planeswalker"}]}]}}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":1}}]}}"#;
const GARGADON: &str = r#"{"Activated":{"cost":[{"Sacrifice":{"filter":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"},{"Type":"Land"}]}]}}],"condition":{"Compare":{"left":{"Count":["This","Suspended",{"In":"Exile"}]},"op":"Ge","right":1}},"from":"Exile","effects":[{"RemoveCounters":{"from":"This","counter":{"Other":"time"}}}]}}"#;
const CHOSEN: &str = r#"{"Activated":{"cost":[{"TapPermanents":{"filter":[{"Type":"Creature"},{"Is":"Attached"},{"Color":"White"}]}}],"limit":"OncePerTurn","targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"},{"Type":"Land"}]}]}}],"effects":[{"Untap":{"what":{"Target":0}}}]}}"#;
const ALMS: &str = r#"{"Activated":{"cost":[{"Mana":"{1}"},{"ExileFromGraveyard":{"filter":["TopOfGraveyard"]}}],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Shield":{"when":{"Damage":{"to":{"Target":0}}},"by":{"PreventUpTo":1},"duration":"UntilEndOfTurn"}}]}}"#;
const NECRATOG: &str = r#"{"Activated":{"cost":[{"ExileFromGraveyard":{"filter":["TopCreatureOfGraveyard"]}}],"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":2}}],"duration":"UntilEndOfTurn"}}]}}"#;
const MACABRE: &str = r#"{"Activated":{"cost":["DiscardSelf"],"from":"Hand","targets":[{"what":{"Object":[{"In":"Graveyard"}]},"bounds":{"min":0,"max":2}}],"effects":[{"Exile":{"what":{"Target":0}}}]}}"#;
const TORNADO: &str = r#"{"Activated":{"cost":[{"Mana":"{2}{G}"},{"PayLife":{"Times":{"by":3,"of":{"Counters":{"on":"This","counter":{"Other":"velocity"}}}}}}],"limit":"OncePerTurn","targets":[{"what":{"Object":[]}}],"effects":[{"Destroy":{"what":{"Target":0}}},{"PutCounters":{"on":"This","counter":{"Other":"velocity"}}}]}}"#;

#[rstest]
#[case::wall_of_forgotten_pharaohs(
    WALL,
    "{T}: This creature deals 1 damage to target player or planeswalker. Activate only if you control a Desert or there is a Desert card in your graveyard.",
    true
)]
#[case::greater_gargadon(
    GARGADON,
    "Sacrifice an artifact, creature, or land: Remove a time counter from this card. Activate only if this card is suspended.",
    true
)]
#[case::natures_chosen(
    CHOSEN,
    "Tap enchanted creature: Untap target artifact, creature, or land. Activate only if enchanted creature is white and untapped and only once each turn.",
    true
)]
#[case::alms(
    ALMS,
    "{1}, Exile the top card of your graveyard: Prevent the next 1 damage that would be dealt to target creature this turn.",
    true
)]
#[case::necratog(
    NECRATOG,
    "Exile the top creature card of your graveyard: This creature gets +2/+2 until end of turn.",
    true
)]
#[case::faerie_macabre(
    MACABRE,
    "Discard this card: Exile up to two target cards from graveyards.",
    true
)]
#[case::tornado(
    TORNADO,
    "{2}{G}, Pay 3 life for each velocity counter on this enchantment: Destroy target permanent and put a velocity counter on this enchantment. Activate only once each turn.",
    true
)]
#[case::tornado_for_two(
    TORNADO,
    "{2}{G}, Pay 2 life for each velocity counter on this enchantment: Destroy target permanent and put a velocity counter on this enchantment. Activate only once each turn.",
    false
)]
#[case::necratog_any_card(
    NECRATOG,
    "Exile the top card of your graveyard: This creature gets +2/+2 until end of turn.",
    false
)]
#[case::gargadon_on_the_battlefield(&GARGADON.replace(r#","from":"Exile""#, ""), "Sacrifice an artifact, creature, or land: Remove a time counter from this card. Activate only if this card is suspended.", false)]
#[case::chosen_black(&CHOSEN.replace("White", "Black"), "Tap enchanted creature: Untap target artifact, creature, or land. Activate only if enchanted creature is white and untapped and only once each turn.", false)]
fn drafts_write_as_printed(#[case] json: &str, #[case] clause: &str, #[case] expected: bool) {
    assert_eq!(reads(json, clause), expected, "{clause}");
}

#[rstest]
#[case::alms("{1}, Exile the top card of your graveyard: Draw a card.")]
#[case::necratog(
    "Exile the top creature card of your graveyard: This creature gets +2/+2 until end of turn."
)]
#[case::faerie_macabre("Discard this card: Exile up to two target cards from graveyards.")]
#[case::tornado("{2}{G}, Pay 3 life for each velocity counter on this enchantment: Draw a card.")]
#[case::greater_gargadon(
    "Sacrifice an artifact, creature, or land: Remove a time counter from this card. Activate only if this card is suspended."
)]
#[case::lands_with_the_same_name(
    "{2}, {T}: Draw a card. Activate only if you control three or more lands with the same name."
)]
fn costs_and_conditions_read_and_write_back(#[case] text: &str) {
    golden(text, ClauseKind::Activated, false);
}

#[rstest]
#[case::one_land_with_the_same_name(
    "{T}: Draw a card. Activate only if you control one or more lands with the same name."
)]
#[case::top_card_of_a_library("Exile the top creature card of your library: Draw a card.")]
#[case::discard_at_random("Discard this card at random: Draw a card.")]
fn a_near_miss_stays_unread(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Activated, false), None, "{text}");
}

#[rstest]
#[case::discard_alone(MACABRE)]
#[case::with_mana(&MACABRE.replace(r#"["DiscardSelf"]"#, r#"[{"Mana":"{2}"},"DiscardSelf"]"#))]
fn the_discard_is_written_as_this_card_not_as_the_name(#[case] json: &str) {
    let written = written_variants(&ability(json));
    assert!(!written.is_empty(), "{json}");
    for wording in &written {
        assert!(wording.contains("Discard this card"), "{wording}");
        assert!(!wording.contains('~'), "{wording}");
    }
}
