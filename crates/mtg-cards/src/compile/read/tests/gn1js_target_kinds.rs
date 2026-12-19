//! Goal: the kind of the one target an `If` asks about is worded for what the target is: a permanent is "a creature",
//! never "a creature card", a card in a graveyard is a card; and the two protection options of an `Either` still fold
//! into "from A or from the color of your choice" when a conditional step follows them.
use super::*;

/// Angelic Intervention, as its card words it: the target is a permanent, the kind is asked of it after the protection.
fn protected(kind: &str) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"AnyOf":[{{"Type":"Creature"}},{{"Type":"Planeswalker"}}]}},{{"ControlledBy":"You"}}]}}}}],"effects":[{{"Either":{{"first":[{{"Continuous":{{"affected":{{"Target":0}},"mods":[{{"AddKeyword":{{"Protection":["Colorless"]}}}}],"duration":"UntilEndOfTurn"}}}}],"second":[{{"Continuous":{{"affected":{{"Target":0}},"mods":["AddProtectionFromChosenColor"],"duration":"UntilEndOfTurn"}}}}]}}}},{{"If":{{"condition":{{"Matches":{{"subject":{{"Target":0}},"selector":[{{"Type":"{kind}"}}]}}}},"then":[{{"PutCounters":{{"on":{{"Target":0}},"counter":"+1/+1"}}}}]}}}}]}}}}"#
    )
}

/// A spell that returns a card from a graveyard and asks its kind.
const RETURNED: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"In":"Graveyard"},{"OwnedBy":"You"}]}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}},{"If":{"condition":{"Matches":{"subject":{"Target":0},"selector":[{"Type":"Creature"}]}},"then":[{"GainLife":{"amount":2}}]}}]}}"#;

/// A spell that destroys a permanent and asks its kind.
const DESTROYED: &str = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Artifact"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}},{"If":{"condition":{"Matches":{"subject":{"Target":0},"selector":[{"Type":"Creature"}]}},"then":[{"GainLife":{"amount":2}}]}}]}}"#;

/// The ability of the JSON.
fn ability(json: &str) -> Ability {
    serde_json::from_str(json).expect("an ability")
}

#[rstest]
#[case::a_creature("Creature", "If it's a creature, put a +1/+1 counter on it.")]
#[case::a_planeswalker("Planeswalker", "If it's a planeswalker, put a +1/+1 counter on it.")]
fn the_folded_protection_meets_the_conditional_step(#[case] kind: &str, #[case] step: &str) {
    let printed = format!(
        "Target creature or planeswalker you control gains protection from colorless or from the color of your choice until end of turn. {step}"
    );
    let texts = written_variants(&ability(&protected(kind)));
    assert!(
        texts.contains(&printed),
        "{printed} not in {} wordings",
        texts.len()
    );
}

#[rstest]
#[case::a_creature_is_no_card(&protected("Creature"), "creature card")]
#[case::a_planeswalker_is_no_card(&protected("Planeswalker"), "planeswalker card")]
#[case::a_destroyed_artifact_is_no_card(DESTROYED, "creature card")]
fn a_permanent_is_never_a_card(#[case] json: &str, #[case] wrong: &str) {
    let texts = written_variants(&ability(json));
    assert!(
        !texts.iter().any(|text| text.contains(wrong)),
        "{wrong} written in {:#?}",
        texts.iter().find(|text| text.contains(wrong))
    );
}

#[rstest]
#[case::a_returned_creature_card(RETURNED, "If it's a creature card, you gain 2 life.")]
#[case::a_destroyed_artifact_is_a_creature(DESTROYED, "If it's a creature, you gain 2 life.")]
fn a_target_is_worded_as_what_it_is(#[case] json: &str, #[case] wanted: &str) {
    let texts = written_variants(&ability(json));
    assert!(
        texts.iter().any(|text| text.ends_with(wanted)),
        "{wanted} not in {texts:#?}"
    );
}
