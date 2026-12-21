//! Goal: a permission to cast from the top of a library, a graveyard or the cards exiled with the card, or as though the spells had flash, reads back as the printed clause, alone or under its condition, and a permission with another zone, kind or limit does not; "you may play the top card of your library" is read, alone or under its condition.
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
#[case::top_card(
    r#""from":"Library","play":true"#,
    None,
    "You may play the top card of your library."
)]
#[case::top_card_named(
    r#""what":["TopOfLibrary"],"from":"Library","play":true"#,
    None,
    "You may play the top card of your library."
)]
#[case::top_card_delirium(r#""from":"Library","play":true"#, Some(r#"{"Compare":{"left":{"CardTypes":[{"In":"Graveyard"},{"OwnedBy":"You"}]},"op":"Ge","right":4}}"#), "As long as there are four or more card types among cards in your graveyard, you may play the top card of your library.")]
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
#[case::top_card_spells_only(r#""from":"Library""#, "You may play the top card of your library.")]
#[case::top_card_creatures(
    r#""what":[{"Type":"Creature"}],"from":"Library","play":true"#,
    "You may play the top card of your library."
)]
#[case::top_card_once(
    r#""from":"Library","play":true,"once":true"#,
    "You may play the top card of your library."
)]
#[case::graveyard_top_card(
    r#""from":"Graveyard","play":true"#,
    "You may play the top card of your library."
)]
fn near_misses_do_not(#[case] fields: &str, #[case] clause: &str) {
    assert!(!written(&may_cast(fields, None), clause));
}

#[rstest]
#[case::permanent_spells(r#""what":[{"AnyOf":[{"Type":"Land"},{"Type":"Artifact"},{"Type":"Battle"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Planeswalker"}]}],"from":"Graveyard","play":true"#, "You may play lands and cast permanent spells from your graveyard.")]
#[case::one_spell_each_turn(
    r#""what":[{"ExiledWith":"This"}],"from":"Exile","once":true,"any_turn":true"#,
    "You may cast spells from among cards exiled with ~. You can't cast more than one spell this way each turn."
)]
#[case::once_each_turn(r#""what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"from":"Library","once":true,"any_turn":true"#, "Once each turn, you may cast an instant or sorcery spell from the top of your library.")]
fn more_permissions_read_back(#[case] fields: &str, #[case] clause: &str) {
    let json = may_cast(fields, None);
    assert!(
        written(&json, clause),
        "{json}: {:?}",
        written_variants(&ability(&json))
    );
}

#[test]
fn exiled_cards_are_not_played_from_among() {
    let json = may_cast(
        r#""what":[{"ExiledWith":"This"}],"from":"Exile","play":true"#,
        None,
    );
    assert!(!written(
        &json,
        "You may play cards from among cards exiled with ~."
    ));
}

#[test]
fn a_counter_rider_reads_back_as_an_additional_counter() {
    let json = r#"{"Rule":{"rule":{"MayCast":{"what":[{"AnyOf":[{"Type":"Land"},{"Subtype":"Mutant"},{"Subtype":"Ninja"},{"Subtype":"Turtle"}]}],"from":"Library","play":true,"riders":[{"EntersWithCounter":"+1/+1"}]}}}}"#;
    let clause = "You may play lands and cast Mutant, Ninja, or Turtle spells from the top of your library. If you cast a creature spell this way, that creature enters with an additional +1/+1 counter on it.";
    assert!(
        written(json, clause),
        "{:?}",
        written_variants(&ability(json))
    );
}

#[rstest]
#[case::look_first(true)]
#[case::look_after(false)]
fn a_look_and_a_permission_over_the_exiled_cards_are_one_sentence(#[case] look_first: bool) {
    let look = ability(
        r#"{"Rule":{"rule":{"LookAtExiled":{"what":[{"ExiledWith":"This"},{"In":"Exile"}]}}}}"#,
    );
    let play = ability(&may_cast(
        r#""what":[{"ExiledWith":"This"}],"from":"Exile","play":true"#,
        None,
    ));
    let (first, second) = if look_first {
        (&look, &play)
    } else {
        (&play, &look)
    };
    let clause = "You may look at cards exiled with ~, and you may play lands and cast spells from among those cards.";
    let texts = crate::compile::read::static_pair_texts(first, second);
    assert!(
        texts.iter().any(|text| same_text(text, clause)),
        "{texts:?}"
    );
}

const CITADEL: &str = r#""what":["TopOfLibrary"],"from":"Library","play":true,"rather":[{"PayLife":{"Stat":{"of":"This","stat":"ManaValue"}}}]"#;
const CITADEL_CLAUSE: &str = "You may play lands and cast spells from the top of your library. If you cast a spell this way, pay life equal to its mana value rather than pay its mana cost.";

#[rstest]
#[case::citadel(CITADEL, CITADEL_CLAUSE, true)]
#[case::paying(
    CITADEL,
    "You may play lands and cast spells from the top of your library. If you cast a spell this way, pay life equal to its mana value rather than paying its mana cost.",
    true
)]
#[case::without_the_life(
    CITADEL,
    "You may play lands and cast spells from the top of your library.",
    false
)]
#[case::power_is_not_mana_value(r#""what":["TopOfLibrary"],"from":"Library","play":true,"rather":[{"PayLife":{"Stat":{"of":"This","stat":"Power"}}}]"#, CITADEL_CLAUSE, false)]
#[case::free_is_not_life(
    r#""what":["TopOfLibrary"],"from":"Library","play":true,"free":true"#,
    CITADEL_CLAUSE,
    false
)]
fn a_cast_for_life_reads_back(#[case] fields: &str, #[case] clause: &str, #[case] expected: bool) {
    let json = may_cast(fields, None);
    assert_eq!(
        written(&json, clause),
        expected,
        "{:?}",
        written_variants(&ability(&json))
    );
}

#[rstest]
#[case::each_of_your_turns(r#""what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"from":"Hand","free":true,"once":true"#, "Once during each of your turns, you may cast an instant or sorcery spell from your hand without paying its mana cost.", true)]
#[case::each_turn(
    r#""what":["Colorless"],"from":"Hand","free":true,"once":true,"any_turn":true"#,
    "Once each turn, you may pay {0} rather than pay the mana cost for a colorless spell you cast from your hand.",
    true
)]
#[case::each_turn_is_not_your_turns(
    r#""what":["Colorless"],"from":"Hand","free":true,"once":true"#,
    "Once each turn, you may pay {0} rather than pay the mana cost for a colorless spell you cast from your hand.",
    false
)]
#[case::graveyard_is_not_hand(r#""what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"from":"Graveyard","free":true,"once":true"#, "Once during each of your turns, you may cast an instant or sorcery spell from your hand without paying its mana cost.", false)]
#[case::paid_is_not_free(
    r#""what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"from":"Hand","once":true"#,
    "Once during each of your turns, you may cast an instant or sorcery spell from your hand without paying its mana cost.",
    false
)]
fn a_free_cast_once_a_turn_reads_back(
    #[case] fields: &str,
    #[case] clause: &str,
    #[case] expected: bool,
) {
    let json = may_cast(fields, None);
    assert_eq!(
        written(&json, clause),
        expected,
        "{:?}",
        written_variants(&ability(&json))
    );
}

#[rstest]
#[case::play_exiled(None, "You may play cards exiled with ~.", true)]
#[case::during_your_turn_for_life(
    Some(r#""YourTurn""#),
    "During your turn, you may play cards exiled with ~. If you cast a spell this way, pay life equal to its mana value rather than pay its mana cost.",
    true
)]
#[case::cast_is_not_play(None, "You may cast spells exiled with ~.", false)]
fn cards_exiled_with_the_card_are_played(
    #[case] condition: Option<&str>,
    #[case] clause: &str,
    #[case] expected: bool,
) {
    let rather = if condition.is_some() {
        r#","rather":[{"PayLife":{"Stat":{"of":"This","stat":"ManaValue"}}}]"#
    } else {
        ""
    };
    let json = may_cast(
        &format!(r#""what":[{{"ExiledWith":"This"}}],"from":"Exile","play":true{rather}"#),
        condition,
    );
    assert_eq!(
        written(&json, clause),
        expected,
        "{:?}",
        written_variants(&ability(&json))
    );
}

/// The condition of delirium, as the reader reads it.
const DELIRIUM: &str = r#"{"Compare":{"left":{"CardTypes":[{"In":"Graveyard"},{"OwnedBy":"You"}]},"op":"Ge","right":4}}"#;

#[rstest]
#[case::alone("You may play the top card of your library.", None)]
#[case::delirium(
    "As long as there are four or more card types among cards in your graveyard, you may play the top card of your library.",
    Some(DELIRIUM)
)]
fn the_top_card_permission_is_read(#[case] text: &str, #[case] condition: Option<&str>) {
    let json = may_cast(r#""from":"Library","play":true"#, condition);
    reads_as(text, ClauseKind::Static, false, &json);
}

#[rstest]
#[case::a_graveyard("You may play the top card of your graveyard.")]
#[case::once("Once each turn, you may play the top card of your library.")]
#[case::an_opponents("You may play the top card of an opponent's library.")]
#[case::look_only("You may look at the top card of your library.")]
fn a_near_top_card_permission_is_not_read(#[case] text: &str) {
    let read = clause(text, ClauseKind::Static, false);
    assert!(
        !read.as_ref().is_some_and(
            |found| found == &ability(&may_cast(r#""from":"Library","play":true"#, None))
        ),
        "{text}: {read:?}"
    );
}
