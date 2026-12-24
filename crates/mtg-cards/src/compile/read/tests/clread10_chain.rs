//! Goal: a spell the player it touched may copy is written as printed for each target and cost, and a near miss (another
//! player, a copy that is not optional or keeps its target, two targets, another spell copied) is never written so.
use super::*;

const COPY: &str = "may copy this spell and may choose a new target for that copy.";

/// The offer to this player to copy a spell.
fn copy(who: &str) -> String {
    format!(
        r#"{{"May":{{"who":{who},"effects":[{{"CopySpell":{{"what":"This","who":{who},"new_targets":true}}}}]}}}}"#
    )
}

/// The same after a cost.
fn paid(who: &str, cost: &str) -> String {
    format!(
        r#"{{"Pay":{{"who":{who},"cost":{cost},"paid":[{}]}}}}"#,
        copy(who)
    )
}

fn written(target: &str, deed: &str, offer: &str) -> Vec<String> {
    let json = format!(r#"{{"Spell":{{"targets":[{target}],"effects":[{deed},{offer}]}}}}"#);
    written_variants(&serde_json::from_str(&json).expect("a spell"))
}

const CREATURE: &str = r#"{"what":{"Object":[{"Type":"Creature"}]}}"#;
const PERMANENT: &str = r#"{"what":{"Object":[{"Not":{"Type":"Land"}}]}}"#;
const ANY: &str = r#"{"what":"AnyTarget"}"#;
const ITS: &str = r#"{"ControllerOf":{"Target":0}}"#;
const THEIRS: &str = r#"{"OrController":{"Target":0}}"#;
const TO_HAND: &str = r#"{"Move":{"what":{"Target":0},"to":"Hand"}}"#;
const HIT: &str = r#"{"DealDamage":{"to":{"Target":0},"amount":3}}"#;

#[rstest]
#[case::mana(
    CREATURE, TO_HAND, &paid(ITS, r#""{U}{U}""#),
    "Return target creature to its owner's hand. Then that creature's controller may pay {U}{U}. If the player does, they "
)]
#[case::a_land(
    PERMANENT, TO_HAND, &paid(ITS, r#"[{"Sacrifice":{"filter":[{"Type":"Land"}]}}]"#),
    "Return target nonland permanent to its owner's hand. Then that permanent's controller may sacrifice a land of their choice. If the player does, they "
)]
#[case::a_card(
    ANY, HIT, &paid(THEIRS, r#"[{"Discard":{}}]"#),
    "~ deals 3 damage to any target. Then that player or that permanent's controller may discard a card. If the player does, they "
)]
#[case::nothing(
    r#"{"what":"Player"}"#, r#"{"Discard":{"who":{"Target":0},"count":2}}"#, &copy(r#"{"Target":0}"#),
    "Target player discards two cards. That player "
)]
fn the_player_touched_may_copy(
    #[case] target: &str,
    #[case] deed: &str,
    #[case] offer: &str,
    #[case] text: &str,
) {
    let said = written(target, deed, offer);
    assert!(said.contains(&format!("{text}{COPY}")), "{said:?}");
}

#[rstest]
#[case::you_copy_it(CREATURE, &copy(r#""You""#))]
#[case::the_owner_copies_it(CREATURE, &copy(r#"{"OwnerOf":{"Target":0}}"#))]
#[case::it_is_copied_when_paid(CREATURE, &format!(
    r#"{{"Pay":{{"who":{ITS},"cost":"{{U}}","paid":[{{"CopySpell":{{"what":"This","who":{ITS},"new_targets":true}}}}]}}}}"#
))]
#[case::it_keeps_its_target(CREATURE, &copy(ITS).replace(r#","new_targets":true"#, ""))]
#[case::another_spell(CREATURE, &copy(ITS).replace(r#""This""#, r#""Triggering""#))]
#[case::up_to_two_targets(
    r#"{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":2}}"#, &copy(ITS)
)]
fn a_near_miss_is_not_written_so(#[case] target: &str, #[case] offer: &str) {
    let said = written(target, TO_HAND, offer);
    let offers = ["controller", "they"].map(|who| format!("{who} {COPY}"));
    assert!(
        !said
            .iter()
            .any(|text| offers.iter().any(|offer| text.contains(offer))),
        "{said:?}"
    );
}
