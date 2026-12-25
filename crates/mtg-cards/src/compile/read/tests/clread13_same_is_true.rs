//! Goal: a list of keywords a group shares is written as the first keyword and "The same is true for" the others, for
//! cards exiled with the source, cards under a counter, a graveyard and the creatures you control, as a static ability
//! in both orders and as an effect of a trigger; a near miss (a group with one more property, a quality of one keyword,
//! another duration, a lone keyword) is never written so.
use super::*;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).expect("an ability"))
}

/// A static ability that gives `who` the keywords of the group.
fn shared(who: &str, group: &str, keywords: &str) -> String {
    format!(
        r#"{{"Static":{{"affected":{who},"mods":[{{"KeywordsOf":{{"from":{{"Each":[{group}]}},"keywords":[{keywords}]}}}}]}}}}"#
    )
}

/// An upkeep trigger that gives your creatures the keywords of the group for the duration.
fn gained(group: &str, keywords: &str, duration: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"StepBegins":{{"step":"Upkeep"}}}},"effects":[{{"Continuous":{{"affected":{{"Each":[{{"Type":"Creature"}},{{"ControlledBy":"You"}}]}},"mods":[{{"KeywordsOf":{{"from":{{"Each":[{group}]}},"keywords":[{keywords}]}}}}],"duration":"{duration}"}}}}]}}}}"#
    )
}

const THIS: &str = r#""This""#;
const EXILED: &str = r#"{"In":"Exile"},{"ExiledWith":"This"}"#;
const BLOOD: &str = r#"{"Type":"Creature"},{"In":"Exile"},{"HasCounter":{"Other":"blood"}}"#;
const GRAVES: &str = r#"{"Type":"Creature"},{"In":"Graveyard"}"#;
const YOURS: &str = r#"{"Type":"Creature"},{"ControlledBy":"You"}"#;
const TWO: &str = r#""Flying","FirstStrike""#;
const FOUR: &str = r#""Flying",{"Landwalk":[]},{"Protection":[]},"Trample""#;
const TURN: &str = "UntilEndOfTurn";

#[rstest]
#[case::exiled(
    shared(THIS, EXILED, FOUR),
    "As long as a card exiled with ~ has flying, ~ has flying. The same is true for landwalk, protection, and trample."
)]
#[case::the_group_last(
    shared(THIS, EXILED, TWO),
    "~ has flying as long as a card exiled with it has flying. The same is true for first strike."
)]
#[case::under_a_counter(
    shared(THIS, BLOOD, TWO),
    "As long as an exiled creature card with a blood counter on it has flying, ~ has flying. The same is true for first strike."
)]
#[case::graveyards(
    shared(THIS, GRAVES, r#""Flying","Fear","Haste""#),
    "As long as a creature card with flying is in a graveyard, ~ has flying. The same is true for fear and haste."
)]
#[case::equipped(
    shared(r#""Attached""#, EXILED, TWO),
    "As long as a card exiled with ~ has flying, equipped creature has flying. The same is true for first strike."
)]
#[case::a_trigger(
    gained(YOURS, TWO, TURN),
    "At the beginning of each upkeep, creatures you control gain flying until end of turn if a creature you control has flying. The same is true for first strike."
)]
fn keywords_of_a_group_are_carried_to_the_others(#[case] json: String, #[case] printed: &str) {
    let found = wordings(&json);
    assert!(found.contains(&printed.to_owned()), "{found:#?}");
}

#[rstest]
#[case::one_more_property(shared(
    THIS,
    r#"{"In":"Exile"},{"ExiledWith":"This"},{"OwnedBy":"You"}"#,
    TWO
))]
#[case::another_zone(shared(THIS, r#"{"Type":"Creature"},{"In":"Hand"}"#, TWO))]
#[case::cards_of_any_kind(shared(THIS, r#"{"In":"Graveyard"}"#, TWO))]
#[case::a_quality(shared(THIS, EXILED, r#""Flying",{"Protection":[{"Color":"Red"}]}"#))]
#[case::a_lone_keyword(shared(THIS, EXILED, r#""Flying""#))]
#[case::opponents(gained(r#"{"Type":"Creature"},{"ControlledBy":"Opponents"}"#, TWO, TURN))]
fn a_near_miss_is_never_written_so(#[case] json: String) {
    let found = wordings(&json);
    assert!(
        !found
            .iter()
            .any(|text| text.contains("The same is true for")),
        "{found:#?}"
    );
}

#[test]
fn the_duration_of_the_step_is_kept() {
    let found = wordings(&gained(YOURS, TWO, "UntilYourNextTurn"));
    assert!(
        !found
            .iter()
            .any(|text| text.contains("until end of turn if a creature you control")),
        "{found:#?}"
    );
}
