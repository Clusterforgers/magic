//! Goal: a permission to cast from the top of a library, a graveyard or the cards exiled with the card, or as though the spells had flash, reads back as the printed clause, alone or under its condition, and a permission with another zone, kind or limit does not.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// A permission with the fields, under the condition when one is given.
fn may_cast(fields: &str, condition: Option<&str>) -> String {
    let held = condition.map_or_else(String::new, |held| format!(r#","condition":{held}"#));
    format!(r#"{{"Rule":{{"rule":{{"MayCast":{{{fields}}}}}{held}}}}}"#)
}

#[rstest]
#[case::lands_top(
    r#""what":[{"Type":"Land"},"TopOfLibrary"],"from":"Library","play":true"#,
    None,
    "You may play lands from the top of your library."
)]
#[case::lands_and_creatures(r#""what":[{"AnyOf":[{"Type":"Land"},{"Type":"Creature"}]},"TopOfLibrary"],"from":"Library","play":true"#, None, "You may play lands and cast creature spells from the top of your library.")]
#[case::two_kinds(
    r#""what":[{"AnyOf":[{"Type":"Artifact"},"Colorless"]},"TopOfLibrary"],"from":"Library""#,
    None,
    "You may cast artifact spells and colorless spells from the top of your library."
)]
#[case::nonland_top(
    r#""what":["TopOfLibrary",{"Not":{"Type":"Land"}},{"Subtype":"Goblin"}],"from":"Library""#,
    None,
    "You may cast Goblin spells from the top of your library."
)]
#[case::keywords(r#""what":["TopOfLibrary",{"AnyOf":[{"HasKeyword":"Flying"},{"HasKeyword":"Flash"}]}],"from":"Library""#, None, "You may cast spells with flash or flying from the top of your library.")]
#[case::once_graveyard(
    r#""what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"from":"Graveyard","once":true"#,
    None,
    "Once during each of your turns, you may cast an instant or sorcery spell from your graveyard."
)]
#[case::exiled(
    r#""what":[{"ExiledWith":"This"}],"from":"Exile","play":true"#,
    None,
    "You may play lands and cast spells from among cards exiled with ~."
)]
#[case::flash(
    r#""what":[{"Type":"Sorcery"}],"flash":true"#,
    None,
    "You may cast sorcery spells as though they had flash."
)]
#[case::any_player_flash(r#""who":"EachPlayer","what":[{"AnyOf":[{"Type":"Creature"},{"Type":"Enchantment"}]}],"flash":true"#, None, "Any player may cast creature and enchantment spells as though they had flash.")]
#[case::your_turn(
    r#""from":"Graveyard","play":true"#,
    Some(r#""YourTurn""#),
    "During your turn, you may play cards from your graveyard."
)]
#[case::coven(r#""what":[{"Type":"Creature"},"TopOfLibrary",{"Not":{"Type":"Land"}}],"from":"Library""#, Some(r#"{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"op":"Ge","right":3}}"#), "As long as you control three or more creatures, you may cast creature spells from the top of your library.")]
fn permissions_read_back(
    #[case] fields: &str,
    #[case] condition: Option<&str>,
    #[case] clause: &str,
) {
    let json = may_cast(fields, condition);
    assert!(
        written(&json, clause),
        "{json}: {:?}",
        written_variants(&ability(&json))
    );
}

#[rstest]
#[case::graveyard_not_top(
    r#""what":[{"Type":"Creature"}],"from":"Graveyard""#,
    "You may cast creature spells from the top of your library."
)]
#[case::any_turn(
    r#""what":[{"Type":"Creature"}],"from":"Library","once":true,"any_turn":true"#,
    "Once during each of your turns, you may cast a creature spell from the top of your library."
)]
#[case::free(
    r#""what":[{"Type":"Creature"}],"from":"Library","free":true"#,
    "You may cast creature spells from the top of your library."
)]
#[case::no_lands(
    r#""what":[{"Type":"Creature"}],"from":"Library""#,
    "You may play lands and cast creature spells from the top of your library."
)]
fn near_misses_do_not(#[case] fields: &str, #[case] clause: &str) {
    assert!(!written(&may_cast(fields, None), clause));
}
