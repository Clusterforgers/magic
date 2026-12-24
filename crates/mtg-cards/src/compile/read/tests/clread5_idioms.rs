//! Goal: what a card is from the moment it enters is a sentence after the move, a change made after it entered is not;
//! a search one step up from the sacrificed permanent and half a library milled are said as printed; near misses (a
//! change made late, another sum, another sacrifice, another player's library, cards drawn for the hand and not for what
//! was discarded, a stolen card under its owner's control, another group, floor or graveyard of a discount) are never written so.
use super::*;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).expect("an ability"))
}

/// A creature card of a graveyard put onto the battlefield at `to`, then `after`.
fn reanimate(to: &str, after: &str) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{{"Type":"Creature"}},{{"In":"Graveyard"}}]}}}}],"effects":[{{"Move":{{"what":{{"Target":0}},"to":{to},"as":"moved"}}}}{after}]}}}}"#
    )
}

const PUT: &str =
    "Put target creature card from a graveyard onto the battlefield under your control.";

#[rstest]
#[case::zombie(
    r#"{"AddSubtype":"Zombie"}"#,
    "It's a Zombie in addition to its other types.",
    true
)]
#[case::creature_types(
    r#"{"AddSubtype":"Zombie"}"#,
    "That creature is a Zombie in addition to its other creature types.",
    true
)]
#[case::black_zombie(
    r#"{"AddSubtype":"Zombie"},{"AddColors":["Black"]}"#,
    "That creature is a black Zombie in addition to its other colors and types.",
    true
)]
#[case::small_spirit(
    r#"{"SetPT":{"power":1,"toughness":1}},{"AddSubtype":"Spirit"},{"AddKeyword":"Flying"}"#,
    "It's a 1/1 Spirit with flying in addition to its other types.",
    true
)]
#[case::artifact(r#"{"SetTypes":["Artifact"]}"#, "It's an artifact.", true)]
#[case::color_left_out(
    r#"{"AddSubtype":"Zombie"},{"AddColors":["Black"]}"#,
    "It's a Zombie in addition to its other types.",
    false
)]
#[case::color_replaced(
    r#"{"AddSubtype":"Zombie"},{"SetColors":["Black"]}"#,
    "That creature is a black Zombie in addition to its other colors and types.",
    false
)]
#[case::artifact_too(r#"{"AddType":"Artifact"}"#, "It's an artifact.", false)]
fn a_card_is_something_from_the_moment_it_enters(
    #[case] becomes: &str,
    #[case] sentence: &str,
    #[case] said: bool,
) {
    let text = format!("{PUT} {sentence}");
    let to = format!(r#"{{"R6502BattlefieldAs":{{"becomes":[{becomes}],"under":"You"}}}}"#);
    assert_eq!(wordings(&reanimate(&to, "")).contains(&text), said);
    // The same change made once the permanent has entered is another rule.
    let late = format!(
        r#",{{"Continuous":{{"affected":{{"Bound":"moved"}},"mods":[{becomes}],"duration":"Forever"}}}}"#
    );
    let plain = reanimate(r#"{"Battlefield":{"under":"You"}}"#, &late);
    assert!(!wordings(&plain).contains(&text));
}

/// The search for a creature card with the mana value `to`, for the sacrifice of `filter`.
fn pod(filter: &str, to: &str, op: &str) -> String {
    format!(
        r#"{{"Activated":{{"cost":["Tap",{{"Sacrifice":{{"filter":[{filter}]}}}}],"timing":"Sorcery","effects":[{{"Search":{{"filter":[{{"Type":"Creature"}},{{"Compare":{{"stat":"ManaValue","op":"{op}","to":{to}}}}}],"as":"found"}}}},{{"Move":{{"what":{{"Bound":"found"}},"to":{{"Battlefield":{{}}}}}}}},{{"Shuffle":{{}}}}]}}}}"#
    )
}

const ONE_MORE: &str = r#"{"Sum":[{"Stat":{"of":"Paid","stat":"ManaValue"}},1]}"#;

#[rstest]
#[case::creature(r#"{"Type":"Creature"}"#, ONE_MORE, "Eq", true)]
#[case::artifact(r#"{"Type":"Artifact"}"#, ONE_MORE, "Eq", false)]
#[case::two_more(
    r#"{"Type":"Creature"}"#,
    r#"{"Sum":[{"Stat":{"of":"Paid","stat":"ManaValue"}},2]}"#,
    "Eq",
    false
)]
#[case::power(
    r#"{"Type":"Creature"}"#,
    r#"{"Sum":[{"Stat":{"of":"Paid","stat":"Power"}},1]}"#,
    "Eq",
    false
)]
#[case::or_less(r#"{"Type":"Creature"}"#, ONE_MORE, "Le", false)]
#[case::the_source(
    r#"{"Type":"Creature"}"#,
    r#"{"Sum":[{"Stat":{"of":"This","stat":"ManaValue"}},1]}"#,
    "Eq",
    false
)]
fn a_search_one_step_up_names_the_sacrificed_permanent(
    #[case] filter: &str,
    #[case] to: &str,
    #[case] op: &str,
    #[case] said: bool,
) {
    let found = wordings(&pod(filter, to, op)).iter().any(|text| {
        text.contains("a creature card with mana value equal to 1 plus the sacrificed creature's mana value, put")
    });
    assert_eq!(found, said);
}

#[rstest]
#[case::target(
    r#"{"Target":0}"#,
    r#"{"Target":0}"#,
    "false",
    "Target player mills half their library, rounded down.",
    true
)]
#[case::rounded_up(
    r#"{"Target":0}"#,
    r#"{"Target":0}"#,
    "true",
    "Target player mills half their library, rounded up.",
    true
)]
#[case::other_rounding(
    r#"{"Target":0}"#,
    r#"{"Target":0}"#,
    "true",
    "Target player mills half their library, rounded down.",
    false
)]
#[case::of_your_library(
    r#"{"Target":0}"#,
    r#""You""#,
    "false",
    "Target player mills half their library, rounded down.",
    false
)]
#[case::all_together(
    r#""EachPlayer""#,
    r#""EachPlayer""#,
    "false",
    "Each player mills half their library, rounded down.",
    false
)]
fn half_a_library_is_the_players_own(
    #[case] who: &str,
    #[case] of: &str,
    #[case] up: &str,
    #[case] text: &str,
    #[case] said: bool,
) {
    let targets = if who.contains("Target") {
        r#""targets":[{"what":"Player"}],"#
    } else {
        ""
    };
    let json = format!(
        r#"{{"Spell":{{{targets}"effects":[{{"Mill":{{"who":{who},"count":{{"Half":{{"of":{{"Count":[{{"In":"Library"}},{{"OwnedBy":{of}}}]}},"up":{up}}}}}}}}}]}}}}"#
    );
    assert_eq!(wordings(&json).contains(&text.to_owned()), said);
}

const THAT_MANY: &str = r#"{"Count":[{"Is":{"Bound":"gone"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]}]}"#;

#[rstest]
#[case::that_many("You", THAT_MANY, "", true)]
#[case::plus_one("You", r#"{"Sum":[MANY,1]}"#, " plus one", true)]
#[case::one_left_out("You", r#"{"Sum":[MANY,1]}"#, "", false)]
#[case::plus_two("You", r#"{"Sum":[MANY,2]}"#, " plus one", false)]
#[case::hand_afterwards("You", r#"{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}"#, "", false)]
#[case::only_the_graveyard(
    "You",
    r#"{"Count":[{"Is":{"Bound":"gone"}},{"In":"Graveyard"}]}"#,
    "",
    false
)]
#[case::as_many_as_an_opponent_holds("Opponents", THAT_MANY, "", false)]
fn a_hand_is_traded_in_for_as_many_cards(
    #[case] whose: &str,
    #[case] drawn: &str,
    #[case] more: &str,
    #[case] said: bool,
) {
    let drawn = drawn.replace("MANY", THAT_MANY);
    let json = format!(
        r#"{{"Spell":{{"effects":[{{"Discard":{{"count":{{"Count":[{{"In":"Hand"}},{{"OwnedBy":"{whose}"}}]}},"as":"gone"}}}},{{"Draw":{{"count":{drawn}}}}}]}}}}"#
    );
    let text = format!("Discard all the cards in your hand, then draw that many cards{more}.");
    assert_eq!(wordings(&json).contains(&text), said);
}

#[rstest]
#[case::yours("Opponent", r#"{"under":"You"}"#, r#"{"Target":0}"#, true)]
#[case::theirs("Opponent", "{}", r#"{"Target":0}"#, false)]
#[case::any_player("Player", r#"{"under":"You"}"#, r#"{"Target":0}"#, false)]
#[case::you_shuffle("Opponent", r#"{"under":"You"}"#, r#""You""#, false)]
fn a_card_is_stolen_from_a_library(
    #[case] target: &str,
    #[case] entry: &str,
    #[case] shuffles: &str,
    #[case] said: bool,
) {
    let json = format!(
        r#"{{"Spell":{{"targets":[{{"what":"{target}"}}],"effects":[{{"Search":{{"of":{{"Target":0}},"filter":[{{"Type":"Creature"}}],"as":"found"}}}},{{"Move":{{"what":{{"Bound":"found"}},"to":{{"Battlefield":{entry}}}}}}},{{"Shuffle":{{"who":{shuffles}}}}}]}}}}"#
    );
    let text = "Search target opponent's library for a creature card and put that card onto the battlefield under your control. Then that player shuffles.";
    assert_eq!(wordings(&json).contains(&text.to_owned()), said);
}

/// A discount of {1} on the activated abilities of the group, with the rest of its fields.
fn discount(applies: &str, rest: &str) -> String {
    format!(
        r#"{{"CostModifier":{{"applies_to":[{applies}],"change":"Reduce","mana":"{{1}}"{rest}}}}}"#
    )
}

const LANDS: &str = r#"{"Type":"Land"},{"ControlledBy":"You"}"#;
const EVERY: &str = r#","activating":"Every""#;
const FLOOR: &str = r#","activating":"Every","least":1"#;
const LESS: &str = "cost {1} less to activate.";
const AT_LEAST: &str = "cost {1} less to activate. This effect can't reduce the mana in that cost to less than one mana.";

#[rstest]
#[case::lands(LANDS, EVERY, "lands you control", LESS, true)]
#[case::foods(
    r#"{"Subtype":"Food"},{"ControlledBy":"You"}"#,
    EVERY,
    "Foods you control",
    LESS,
    true
)]
#[case::all_creatures(r#"{"Type":"Creature"}"#, FLOOR, "creatures", AT_LEAST, true)]
#[case::artifact_tokens(
    r#"{"Type":"Artifact"},"Token",{"ControlledBy":"You"}"#,
    EVERY,
    "artifact tokens you control",
    LESS,
    true
)]
#[case::floor_left_out(LANDS, FLOOR, "lands you control", LESS, false)]
#[case::no_floor(LANDS, EVERY, "lands you control", AT_LEAST, false)]
#[case::mana_abilities_too(LANDS, r#","activating":"Any""#, "lands you control", LESS, false)]
#[case::of_the_spells(LANDS, "", "lands you control", LESS, false)]
#[case::a_target_named(
    LANDS,
    r#","activating":"Every","targeting":["This"]"#,
    "lands you control",
    LESS,
    false
)]
#[case::everyones(r#"{"Type":"Land"}"#, EVERY, "lands you control", LESS, false)]
fn activated_abilities_of_a_group_are_cheaper(
    #[case] applies: &str,
    #[case] rest: &str,
    #[case] group: &str,
    #[case] less: &str,
    #[case] said: bool,
) {
    let text = format!("Activated abilities of {group} {less}");
    assert_eq!(wordings(&discount(applies, rest)).contains(&text), said);
}

#[rstest]
#[case::yours(
    r#""Spell",{"WasCast":{"from":"Graveyard"}},{"OwnedBy":"You"},{"ControlledBy":"You"}"#,
    true
)]
#[case::any_graveyard(
    r#""Spell",{"WasCast":{"from":"Graveyard"}},{"ControlledBy":"You"}"#,
    false
)]
#[case::from_exile(
    r#""Spell",{"WasCast":{"from":"Exile"}},{"OwnedBy":"You"},{"ControlledBy":"You"}"#,
    false
)]
#[case::by_anyone(r#""Spell",{"WasCast":{"from":"Graveyard"}},{"OwnedBy":"You"}"#, false)]
fn spells_from_your_graveyard_are_cheaper(#[case] applies: &str, #[case] said: bool) {
    let text = "Spells you cast from your graveyard cost {1} less to cast.".to_owned();
    assert_eq!(wordings(&discount(applies, "")).contains(&text), said);
}

/// A creature card of a graveyard exiled, up to `most`, then a token that copies `of` with the changes.
fn copied(most: u32, of: &str, except: &str, entry: &str) -> String {
    format!(
        r#"{{"Activated":{{"cost":["Tap"],"targets":[{{"what":{{"Object":[{{"Type":"Creature"}},{{"In":"Graveyard"}}]}},"bounds":{{"min":{most},"max":{most}}}}}],"effects":[{{"Exile":{{"what":{{"Target":0}},"as":"exiled"}}}},{{"CreateToken":{{"token":{{"CopyOf":{{"of":{of},"except":[{except}]}}}}{entry}}}}}]}}}}"#
    )
}

const EXILED: &str = r#"{"Bound":"exiled"}"#;
const ZOMBIE: &str = r#"{"SetPT":{"power":4,"toughness":4}},{"SetColors":["Black"]},{"SetCreatureTypes":["Zombie"]}"#;

#[rstest]
#[case::zombie(
    1,
    EXILED,
    ZOMBIE,
    "",
    "Create a token that's a copy of it, except it's a 4/4 black Zombie.",
    true
)]
#[case::that_card(
    1,
    EXILED,
    ZOMBIE,
    "",
    "Create a token that's a copy of that card, except it's a 4/4 black Zombie.",
    true
)]
#[case::tapped(
    1,
    EXILED,
    ZOMBIE,
    r#","tapped":true"#,
    "Create a tapped token that's a copy of it, except it's a 4/4 black Zombie.",
    true
)]
#[case::as_well(
    1,
    EXILED,
    r#"{"AddSubtype":"Nightmare"}"#,
    "",
    "Create a token that's a copy of it, except it's a Nightmare in addition to its other types.",
    true
)]
#[case::untapped(
    1,
    EXILED,
    ZOMBIE,
    r#","tapped":true"#,
    "Create a token that's a copy of it, except it's a 4/4 black Zombie.",
    false
)]
#[case::other_types_kept(
    1,
    EXILED,
    r#"{"SetPT":{"power":4,"toughness":4}},{"SetColors":["Black"]},{"AddSubtype":"Zombie"}"#,
    "",
    "Create a token that's a copy of it, except it's a 4/4 black Zombie.",
    false
)]
#[case::color_left_out(
    1,
    EXILED,
    r#"{"SetPT":{"power":4,"toughness":4}},{"SetCreatureTypes":["Zombie"]}"#,
    "",
    "Create a token that's a copy of it, except it's a 4/4 black Zombie.",
    false
)]
#[case::two_cards(
    2,
    EXILED,
    ZOMBIE,
    "",
    "Create a token that's a copy of it, except it's a 4/4 black Zombie.",
    false
)]
#[case::of_the_source(
    1,
    r#""This""#,
    ZOMBIE,
    "",
    "Create a token that's a copy of it, except it's a 4/4 black Zombie.",
    false
)]
fn a_token_copies_a_card_as_something_else(
    #[case] most: u32,
    #[case] of: &str,
    #[case] except: &str,
    #[case] entry: &str,
    #[case] sentence: &str,
    #[case] said: bool,
) {
    let found = wordings(&copied(most, of, except, entry))
        .iter()
        .any(|text| text.starts_with("{T}: Exile ") && text.ends_with(sentence));
    assert_eq!(found, said);
}

/// What an attached permanent does to its creature.
fn attached(mods: &str) -> String {
    format!(r#"{{"Static":{{"affected":"Attached","mods":[{mods}]}}}}"#)
}

const PLUS: &str = r#"{"ModifyPT":{"power":1,"toughness":1}}"#;
const ROGUE: &str = r#"{"AddSubtype":"Rogue"}"#;
const DRAWS: &str = r#"{"GrantAbility":{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"Draw":{}}]}}}"#;

#[rstest]
#[case::size_ability_kind(&[PLUS, ROGUE, DRAWS], r#"Equipped creature gets +1/+1, has "Whenever ~ attacks, draw a card," and is a Rogue in addition to its other types."#, true)]
#[case::kind_before_ability(&[PLUS, ROGUE, DRAWS], r#"Equipped creature gets +1/+1, is a Rogue in addition to its other types, and has "Whenever ~ attacks, draw a card.""#, true)]
#[case::two_parts(&[ROGUE, DRAWS], r#"Equipped creature has "Whenever ~ attacks, draw a card" and is a Rogue in addition to its other types."#, true)]
#[case::color(&[PLUS, r#"{"AddKeyword":"Flying"}"#, r#"{"AddColors":["White"]}"#, r#"{"AddSubtype":"Angel"}"#], "Equipped creature gets +1/+1, has flying, and is a white Angel in addition to its other colors and types.", true)]
#[case::base_size(&[r#"{"SetPT":{"power":5,"toughness":5}}"#, r#"{"AddKeyword":"Menace"}"#, ROGUE], "Equipped creature has base power and toughness 5/5, has menace, and is a Rogue in addition to its other types.", true)]
#[case::color_left_out(&[PLUS, r#"{"AddColors":["White"]}"#, ROGUE], "Equipped creature gets +1/+1 and is a Rogue in addition to its other types.", false)]
#[case::only_that_color(&[PLUS, r#"{"SetColors":["White"]}"#, r#"{"AddSubtype":"Angel"}"#], "Equipped creature gets +1/+1 and is a white Angel in addition to its other colors and types.", false)]
#[case::abilities_lost(&[PLUS, "\"LoseAbilities\"", ROGUE], "Equipped creature gets +1/+1 and is a Rogue in addition to its other types.", false)]
#[case::other_size(&[PLUS, ROGUE], "Equipped creature gets +1/+0 and is a Rogue in addition to its other types.", false)]
fn an_attached_permanent_makes_its_creature_something_too(
    #[case] mods: &[&str],
    #[case] text: &str,
    #[case] said: bool,
) {
    assert_eq!(
        wordings(&attached(&mods.join(","))).contains(&text.to_owned()),
        said
    );
}

/// What a rule does to a group.
fn grouped(group: &str, mods: &str) -> String {
    format!(r#"{{"Static":{{"affected":{{"Each":[{group}]}},"mods":[{mods}]}}}}"#)
}

const ARTIFACTS: &str = r#"{"Type":"Artifact"},{"ControlledBy":"You"}"#;
const FOOD: &str = r#"{"AddSubtype":"Food"}"#;

#[rstest]
#[case::foods(ARTIFACTS, &[FOOD, DRAWS], r#"Artifacts you control are Foods in addition to their other types and have "Whenever ~ attacks, draw a card.""#, true)]
#[case::each(r#"{"Type":"Creature"},{"ControlledBy":"You"}"#, &[ROGUE, DRAWS], r#"Each creature you control is a Rogue in addition to its other creature types and has "Whenever ~ attacks, draw a card.""#, true)]
#[case::food_artifacts(r#"{"Type":"Creature"},"Other""#, &[r#"{"AddType":"Artifact"}"#, FOOD, DRAWS], r#"Other creatures are Food artifacts in addition to their other types and have "Whenever ~ attacks, draw a card.""#, true)]
#[case::type_left_out(r#"{"Type":"Creature"},"Other""#, &[r#"{"AddType":"Artifact"}"#, FOOD], "Other creatures are Foods in addition to their other types.", false)]
#[case::everyones(r#"{"Type":"Artifact"}"#, &[FOOD, DRAWS], r#"Artifacts you control are Foods in addition to their other types and have "Whenever ~ attacks, draw a card.""#, false)]
#[case::ability_left_out(ARTIFACTS, &[FOOD, DRAWS], "Artifacts you control are Foods in addition to their other types.", false)]
#[case::nothing_else(ARTIFACTS, &[r#"{"SetTypes":["Artifact"]}"#, FOOD], "Artifacts you control are Foods in addition to their other types.", false)]
fn a_group_is_something_too(
    #[case] group: &str,
    #[case] mods: &[&str],
    #[case] text: &str,
    #[case] said: bool,
) {
    assert_eq!(
        wordings(&grouped(group, &mods.join(","))).contains(&text.to_owned()),
        said
    );
}
