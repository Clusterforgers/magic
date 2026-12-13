//! Goal: the parts of the cost of an activated ability (r2d) read into the DSL as the cards mean them (grandeur, untapping, the enchanted permanent, processors, the top of the library, blight, a choice of two kinds to sacrifice) and write back as the same text, and a near miss stays unread.
use rstest::rstest;

use super::*;

/// A `: Draw a card.` ability with the cost before it.
fn paid(cost: &str) -> String {
    format!("{cost}: Draw a card.")
}

/// The JSON of that ability with the cost.
fn costing(cost: &str) -> String {
    format!(r#"{{"Activated":{{"cost":{cost},"effects":[{{"Draw":{{}}}}]}}}}"#)
}

#[rstest]
#[case::grandeur(
    "Discard another card named ~",
    r#"[{"Discard":{"filter":["Other",{"SharesName":"This"}]}}]"#
)]
#[case::untap_one(
    "{W}, {T}, Untap a tapped creature you control",
    r#"[{"Mana":"{W}"},"Tap",{"UntapPermanents":{"filter":[{"Type":"Creature"}]}}]"#
)]
#[case::untap_several(
    "{T}, Untap two tapped creatures you control",
    r#"["Tap",{"UntapPermanents":{"filter":[{"Type":"Creature"}],"count":2}}]"#
)]
#[case::untap_blue(
    "{U/R}{U/R}, {Q}, Untap two tapped blue creatures you control",
    r#"[{"Mana":"{U/R}{U/R}"},"Untap",{"UntapPermanents":{"filter":[{"Type":"Creature"},{"Color":"Blue"}],"count":2}}]"#
)]
#[case::tap_enchanted_creature(
    "Tap enchanted creature",
    r#"[{"TapPermanents":{"filter":[{"Is":"Attached"},{"Type":"Creature"}]}}]"#
)]
#[case::tap_enchanted_land(
    "Tap enchanted land",
    r#"[{"TapPermanents":{"filter":[{"Is":"Attached"},{"Type":"Land"}]}}]"#
)]
#[case::sacrifice_enchanted_creature(
    "{R}, Sacrifice enchanted creature",
    r#"[{"Mana":"{R}"},{"Sacrifice":{"filter":[{"Is":"Attached"},{"Type":"Creature"}]}}]"#
)]
#[case::processor(
    "{2}, Put a card an opponent owns from exile into that player's graveyard",
    r#"[{"Mana":"{2}"},{"ExiledToGraveyard":{"filter":[{"OwnedBy":"Opponents"}]}}]"#
)]
#[case::top_card_of_library(
    "{2}, Exile the top card of your library",
    r#"[{"Mana":"{2}"},{"ExileTop":1}]"#
)]
#[case::top_cards_of_library(
    "{R}, Exile the top ten cards of your library",
    r#"[{"Mana":"{R}"},{"ExileTop":10}]"#
)]
#[case::blight("{T}, Blight 2", r#"["Tap",{"Blight":2}]"#)]
#[case::any_permanent(
    "{1}, Sacrifice a permanent",
    r#"[{"Mana":"{1}"},{"Sacrifice":{"filter":[]}}]"#
)]
#[case::another_creature_or_an_artifact(
    "{1}, Sacrifice another creature or an artifact",
    r#"[{"Mana":"{1}"},{"Sacrifice":{"filter":[{"AnyOf":[{"Type":"Creature"},{"Type":"Artifact"}]},"Other"]}}]"#
)]
#[case::an_artifact_or_another_creature(
    "{2}, Sacrifice an artifact or another creature",
    r#"[{"Mana":"{2}"},{"OneOf":[[{"Sacrifice":{"filter":[{"Type":"Artifact"}]}}],[{"Sacrifice":{"filter":[{"Type":"Creature"},"Other"]}}]]}]"#
)]
#[case::tap_two_others(
    "Tap two other untapped artifacts you control",
    r#"[{"TapPermanents":{"filter":[{"Type":"Artifact"},"Other"],"count":2}}]"#
)]
#[case::return_two(
    "{U}{U}, Return two Islands you control to their owner's hand",
    r#"[{"Mana":"{U}{U}"},{"ReturnToHand":{"filter":[{"Subtype":"Island"}],"count":2}}]"#
)]
fn cost_parts_read_as_the_card_means_them(#[case] cost: &str, #[case] json: &str) {
    reads_as(&paid(cost), ClauseKind::Activated, false, &costing(json));
}

#[rstest]
#[case::grandeur_of_another_name("Discard another card named Island: Draw a card.")]
#[case::enchanted_artifact("Tap enchanted artifact: Draw a card.")]
#[case::processor_into_your_graveyard(
    "Put a card an opponent owns from exile into your graveyard: Draw a card."
)]
#[case::blight_one_as_a_word("Blight one: Draw a card.")]
fn a_near_miss_stays_unread(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Activated, false), None, "{text}");
}
