//! Goal: sentences about several cards or players are written for the rules that play them: a search for cards with
//! different names, an opponent who chooses some of the cards found or one of two piles, each player who puts cards onto
//! the battlefield, what is done with the group of a creature type chosen first, and a static ability over every zone. A
//! near miss (a search without the demand, another chooser,
//! another count, other cards, other zones) is never written so.
use super::*;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).expect("an ability"))
}

/// A spell with these steps.
fn spell(steps: &str) -> String {
    format!(r#"{{"Spell":{{"effects":[{steps}]}}}}"#)
}

/// A search for up to `max` cards of `filter`, put `to`, then a shuffle.
fn search(filter: &str, max: &str, fields: &str, to: &str) -> String {
    spell(&format!(
        r#"{{"Search":{{"filter":[{filter}],"count":{{"min":0,"max":{max}}},{fields}"as":"found"}}}},{{"Move":{{"what":{{"Bound":"found"}},"to":{to}}}}},{{"Shuffle":{{}}}}"#
    ))
}

const APART: &str = r#""reveal":true,"distinct":true,"#;

#[rstest]
#[case::creatures(
    r#"{"Type":"Creature"}"#,
    "2",
    APART,
    r#""Hand""#,
    "Search your library for up to two creature cards with different names, reveal them, put them into your hand, then shuffle."
)]
#[case::auras(
    r#"{"Subtype":"Aura"}"#,
    "3",
    APART,
    r#""Hand""#,
    "Search your library for up to three Aura cards with different names, reveal them, put them into your hand, then shuffle."
)]
#[case::onto_the_battlefield(
    r#"{"Type":"Creature"},{"Subtype":"Minotaur"}"#,
    "4",
    r#""distinct":true,"#,
    r#"{"Battlefield":{}}"#,
    "Search your library for up to four Minotaur creature cards with different names, put them onto the battlefield, then shuffle."
)]
#[case::of_a_mana_value(
    r#"{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"Eq","to":"X"}}"#,
    "\"X\"",
    APART,
    r#""Hand""#,
    "Search your library for up to X creature cards with different names that each have mana value X, reveal them, put them into your hand, then shuffle."
)]
fn a_search_says_that_the_names_differ(
    #[case] filter: &str,
    #[case] max: &str,
    #[case] fields: &str,
    #[case] to: &str,
    #[case] said: &str,
) {
    let written = wordings(&search(filter, max, fields, to));
    assert!(written.iter().any(|text| text == said), "{written:?}");
}

#[rstest]
#[case::no_demand(r#"{"Type":"Creature"}"#, "2", r#""reveal":true,"#)]
#[case::one_card(r#"{"Type":"Creature"}"#, "1", APART)]
fn a_search_without_the_demand_never_says_so(
    #[case] filter: &str,
    #[case] max: &str,
    #[case] fields: &str,
) {
    let written = wordings(&search(filter, max, fields, r#""Hand""#));
    assert!(
        written.iter().all(|text| !text.contains("different names")),
        "{written:?}"
    );
}

/// Up to four different land cards of which `who` chooses `count`; the chosen ones go `to`, the others into the hand.
fn chosen_by(who: &str, count: &str, to: &str, after: &str) -> String {
    spell(&format!(
        r#"{{"Search":{{"filter":[{{"Type":"Land"}}],"count":{{"min":0,"max":4}},"reveal":true,"distinct":true,"as":"found"}}}},{{"Choose":{{"who":{who},"from":{{"Bound":"found"}},"count":{count},"as":"chosen","rest_as":"rest"}}}},{{"Move":{{"what":{{"Bound":"chosen"}},"to":{to}}}}},{{"Move":{{"what":{{"Bound":"rest"}},"to":"Hand"}}}}{after}"#
    ))
}

const SHUFFLE: &str = r#",{"Shuffle":{}}"#;
const TWO: &str = r#"{"min":2,"max":2}"#;

#[rstest]
#[case::graveyard(
    r#""Graveyard""#,
    SHUFFLE,
    "Search your library for up to four land cards with different names and reveal them. An opponent chooses two of those cards. Put the chosen cards into your graveyard and the rest into your hand. Then shuffle."
)]
#[case::library(
    r#"{"Library":{"place":"Shuffled"}}"#,
    "",
    "Search your library for up to four land cards with different names and reveal them. An opponent chooses two of those cards. Shuffle the chosen cards into your library and put the rest into your hand."
)]
fn an_opponent_chooses_some_of_the_cards_found(
    #[case] to: &str,
    #[case] after: &str,
    #[case] said: &str,
) {
    let written = wordings(&chosen_by(r#""Opponents""#, TWO, to, after));
    assert!(written.iter().any(|text| text == said), "{written:?}");
}

#[rstest]
#[case::you(r#""You""#, TWO, SHUFFLE)]
#[case::each_player(r#""EachPlayer""#, TWO, SHUFFLE)]
#[case::up_to_two(r#""Opponents""#, r#"{"min":0,"max":2}"#, SHUFFLE)]
#[case::no_shuffle(r#""Opponents""#, TWO, "")]
fn another_choice_is_not_an_opponents_two(
    #[case] who: &str,
    #[case] count: &str,
    #[case] after: &str,
) {
    let written = wordings(&chosen_by(who, count, r#""Graveyard""#, after));
    assert!(
        written
            .iter()
            .all(|text| !text.contains("An opponent chooses two")),
        "{written:?}"
    );
}

/// The top `count` cards revealed and separated with `piles` in the separation; the pile named `kept` into the hand.
fn piles(count: &str, piles: &str, kept: &str, left: &str) -> String {
    spell(&format!(
        r#"{{"LookAtTop":{{"count":{count},"as":"top"}}}},{{"Reveal":{{"what":{{"Bound":"top"}}}}}},{{"SeparatePiles":{{"what":{{"Bound":"top"}},{piles}"as":"one","rest_as":"other"}}}},{{"Move":{{"what":{{"Bound":"{kept}"}},"to":"Hand"}}}},{{"Move":{{"what":{{"Bound":"{left}"}},"to":"Graveyard"}}}}"#
    ))
}

const BY_OPPONENT: &str = r#""chooser":"Opponents","#;

#[rstest]
#[case::five("5", "five")]
#[case::x("\"X\"", "X")]
#[case::x_plus_one(r#"{"Sum":["X",1]}"#, "X plus one")]
fn an_opponent_chooses_a_pile(#[case] count: &str, #[case] word: &str) {
    let written = wordings(&piles(count, BY_OPPONENT, "one", "other"));
    let said = format!(
        "Reveal the top {word} cards of your library and separate them into two piles. An opponent chooses one of those piles. Put that pile into your hand and the other into your graveyard."
    );
    assert!(written.contains(&said), "{written:?}");
}

#[rstest]
#[case::the_other_pile(BY_OPPONENT, "other", "one")]
#[case::you_choose(r#""chooser":"You","#, "one", "other")]
#[case::an_opponent_separates(r#""who":"Opponents","chooser":"Opponents","#, "one", "other")]
#[case::face_down(r#""face_down":"One","chooser":"Opponents","#, "one", "other")]
fn another_pile_is_not_the_opponents(#[case] made: &str, #[case] kept: &str, #[case] left: &str) {
    let written = wordings(&piles("5", made, kept, left));
    assert!(
        written
            .iter()
            .all(|text| !text.contains("An opponent chooses one of those piles. Put that pile")),
        "{written:?}"
    );
}

/// Each of `over` puts `count` of their own `cards` in `zone` onto the battlefield.
fn each_puts(over: &str, cards: &str, zone: &str, count: &str) -> String {
    spell(&format!(
        r#"{{"RepeatEach":{{"over":"{over}","as":"p","effects":[{{"Choose":{{"who":{{"Bound":"p"}},"from":{{"Each":[{cards},{{"In":"{zone}"}},{{"OwnedBy":{{"Bound":"p"}}}}]}}{count},"as":"picked"}}}},{{"Move":{{"what":{{"Bound":"picked"}},"to":{{"Battlefield":{{}}}}}}}}]}}}}"#
    ))
}

const CREATURE: &str = r#"{"Type":"Creature"}"#;
/// Any number: as many as the player has of the same cards.
const ALL_OF_THEM: &str = r#","count":{"min":0,"max":{"Count":[{"Type":"Creature"},{"OwnedBy":{"Bound":"p"}},{"In":"Hand"}]}}"#;

#[rstest]
#[case::graveyard(
    "EachPlayer",
    CREATURE,
    "Graveyard",
    "",
    "Each player puts a creature card from their graveyard onto the battlefield."
)]
#[case::any_number(
    "EachPlayer",
    CREATURE,
    "Hand",
    ALL_OF_THEM,
    "Each player may put any number of creature cards from their hand onto the battlefield."
)]
#[case::opponents(
    "Opponents",
    CREATURE,
    "Hand",
    ALL_OF_THEM,
    "Each opponent may put any number of creature cards from their hand onto the battlefield."
)]
#[case::from_their_hand(
    "OtherPlayers",
    r#"{"AnyOf":[{"Type":"Artifact"},{"Type":"Enchantment"}]}"#,
    "Hand",
    r#","count":{"min":0,"max":1}"#,
    "Each other player may put an artifact or enchantment card onto the battlefield from their hand."
)]
fn each_player_puts_cards_onto_the_battlefield(
    #[case] over: &str,
    #[case] cards: &str,
    #[case] zone: &str,
    #[case] count: &str,
    #[case] said: &str,
) {
    let written = wordings(&each_puts(over, cards, zone, count));
    assert!(written.iter().any(|text| text == said), "{written:?}");
}

#[rstest]
#[case::another_group(r#","count":{"min":0,"max":{"Count":[{"Type":"Land"},{"OwnedBy":{"Bound":"p"}},{"In":"Hand"}]}}"#)]
#[case::another_zone(r#","count":{"min":0,"max":{"Count":[{"Type":"Creature"},{"OwnedBy":{"Bound":"p"}},{"In":"Graveyard"}]}}"#)]
#[case::at_least_one(r#","count":{"min":1,"max":{"Count":[{"Type":"Creature"},{"OwnedBy":{"Bound":"p"}},{"In":"Hand"}]}}"#)]
#[case::up_to_two(r#","count":{"min":0,"max":2}"#)]
fn another_count_is_not_any_number(#[case] count: &str) {
    let written = wordings(&each_puts("EachPlayer", CREATURE, "Hand", count));
    assert!(
        written.iter().all(|text| !text.contains("any number")),
        "{written:?}"
    );
}

/// The top four cards revealed, up to one creature card and up to one card of the `second` group put `to`, the rest into
/// the graveyard.
fn two_kinds(second: &str, count: &str, to: &str) -> String {
    let top = r#"{"In":"Library"},{"Is":{"Bound":"top"}}"#;
    // Both go to one place at once; to two places they go one after the other.
    let moved = if to == r#""Hand""# {
        r#"{"Move":{"what":{"Union":[{"Bound":"kept2"},{"Bound":"kept3"}]},"to":"Hand"}}"#
            .to_owned()
    } else {
        format!(
            r#"{{"Move":{{"what":{{"Bound":"kept2"}},"to":"Hand"}}}},{{"Move":{{"what":{{"Bound":"kept3"}},"to":{to}}}}}"#
        )
    };
    spell(&format!(
        r#"{{"LookAtTop":{{"count":4,"as":"top"}}}},{{"Reveal":{{"what":{{"Bound":"top"}}}}}},{{"Choose":{{"from":{{"Each":[{top},{{"Type":"Creature"}}]}},"count":{{"min":0,"max":1}},"as":"kept2"}}}},{{"Choose":{{"from":{{"Each":[{top},{second}]}},"count":{count},"as":"kept3"}}}},{moved},{{"Move":{{"what":{{"Bound":"top"}},"to":"Graveyard"}}}}"#
    ))
}

const UP_TO_ONE: &str = r#"{"min":0,"max":1}"#;

#[rstest]
#[case::land(r#"{"Type":"Land"}"#, "a land card")]
#[case::enchantment(r#"{"Type":"Enchantment"}"#, "an enchantment card")]
fn a_card_of_each_of_two_kinds(#[case] kind: &str, #[case] noun: &str) {
    let second = format!(r#"{kind},{{"Not":{{"Is":{{"Bound":"kept2"}}}}}}"#);
    let written = wordings(&two_kinds(&second, UP_TO_ONE, r#""Hand""#));
    let said = format!(
        "Reveal the top four cards of your library. You may put a creature card and/or {noun} from among them into your hand. Put the rest into your graveyard."
    );
    assert!(written.contains(&said), "{written:?}");
}

#[rstest]
#[case::the_same_card_twice(r#"{"Type":"Land"}"#, UP_TO_ONE, r#""Hand""#)]
#[case::two_of_the_second(
    r#"{"Type":"Land"},{"Not":{"Is":{"Bound":"kept2"}}}"#,
    r#"{"min":0,"max":2}"#,
    r#""Hand""#
)]
#[case::one_after_the_other(
    r#"{"Type":"Land"},{"Not":{"Is":{"Bound":"kept2"}}}"#,
    UP_TO_ONE,
    r#"{"Battlefield":{}}"#
)]
fn another_pair_is_not_one_and_or_the_other(
    #[case] second: &str,
    #[case] count: &str,
    #[case] to: &str,
) {
    let written = wordings(&two_kinds(second, count, to));
    assert!(
        written
            .iter()
            .all(|text| !text.contains("creature card and/or a land card")),
        "{written:?}"
    );
}

/// A creature type chosen as `kind`, then `step`.
fn type_chosen(step: &str) -> String {
    spell(&format!(
        r#"{{"ChooseValue":{{"kind":"CreatureType","as":"kind"}}}},{step}"#
    ))
}

/// A card drawn for each object of the group.
fn draw_for(group: &str) -> String {
    format!(r#"{{"Draw":{{"count":{{"Count":[{group}]}}}}}}"#)
}

/// -1/-1 until end of turn for each creature of the group.
fn weaken(group: &str) -> String {
    format!(
        r#"{{"Continuous":{{"affected":{{"Each":[{group}]}},"mods":[{{"ModifyPT":{{"power":-1,"toughness":-1}}}}],"duration":"UntilEndOfTurn"}}}}"#
    )
}

const PERMANENTS: &str = r#"{"ChosenAs":"kind"},{"ControlledBy":"You"}"#;
const CREATURES: &str = r#"{"Type":"Creature"},{"ChosenAs":"kind"},{"ControlledBy":"You"}"#;

/// A card for each creature of the type, then one for each permanent of it.
fn two_groups() -> String {
    format!("{},{}", draw_for(CREATURES), draw_for(PERMANENTS))
}

#[rstest]
#[case::permanents(
    draw_for(PERMANENTS),
    "Choose a creature type. Draw a card for each permanent you control of that type."
)]
#[case::creatures(
    draw_for(CREATURES),
    "Choose a creature type. Draw a card for each creature you control of that type."
)]
#[case::after_the_type(
    draw_for(PERMANENTS),
    "Choose a creature type. Draw a card for each permanent of the chosen type you control."
)]
#[case::your_creatures(
    weaken(CREATURES),
    "Choose a creature type. Creatures you control of the chosen type get -1/-1 until end of turn."
)]
#[case::every_creature(
    weaken(r#"{"Type":"Creature"},{"ChosenAs":"kind"}"#),
    "Choose a creature type. All creatures of that type get -1/-1 until end of turn."
)]
#[case::the_others(
    weaken(r#"{"Type":"Creature"},{"Not":{"ChosenAs":"kind"}}"#),
    "Choose a creature type. Creatures that aren't of the chosen type get -1/-1 until end of turn."
)]
// Each group is said by its own noun.
#[case::two_groups(
    two_groups(),
    "Choose a creature type. Draw a card for each creature you control of that type. Draw a card for each permanent you control of that type."
)]
#[case::of_your_choice(
    weaken(r#"{"Type":"Creature"},{"ChosenAs":"kind"}"#),
    "Creatures of the creature type of your choice get -1/-1 until end of turn."
)]
fn the_group_of_a_chosen_type(#[case] step: String, #[case] said: &str) {
    let written = wordings(&type_chosen(&step));
    assert!(written.iter().any(|text| text == said), "{written:?}");
}

#[rstest]
#[case::creatures_are_not_permanents(draw_for(CREATURES), "permanent")]
#[case::permanents_are_not_creatures(draw_for(PERMANENTS), "each creature")]
#[case::the_second_group_is_not_the_first(
    two_groups(),
    "creature you control of that type. Draw a card for each creature"
)]
#[case::the_first_group_is_not_the_second(
    two_groups(),
    "each permanent you control of that type. Draw"
)]
#[case::another_choice(
    draw_for(r#"{"ChosenAs":"other"},{"ControlledBy":"You"}"#),
    "of that type"
)]
#[case::no_type(draw_for(r#"{"ControlledBy":"You"}"#), "of that type")]
#[case::a_named_type(
    draw_for(r#"{"Subtype":"Zombie"},{"ControlledBy":"You"}"#),
    "of that type"
)]
#[case::of_the_type_is_not_the_others(
    weaken(r#"{"Type":"Creature"},{"ChosenAs":"kind"}"#),
    "aren't"
)]
#[case::everyone_is_not_you(weaken(r#"{"Type":"Creature"},{"ChosenAs":"kind"}"#), "you control")]
fn another_group_is_never_said_so(#[case] step: String, #[case] never: &str) {
    let written = wordings(&type_chosen(&step));
    assert!(
        written.iter().all(|text| !text.contains(never)),
        "{written:?}"
    );
}

/// A static ability with `mods` over the cards of `who` in the `zones`.
fn everywhere(who: &str, zones: &[&str], mods: &str) -> String {
    let zones: Vec<String> = zones
        .iter()
        .map(|zone| format!(r#"{{"In":"{zone}"}}"#))
        .collect();
    format!(
        r#"{{"Static":{{"affected":{{"Each":[{{"Type":"Creature"}},{who},{{"AnyOf":[{}]}}]}},"mods":[{mods}]}}}}"#,
        zones.join(",")
    )
}

const ZONES: [&str; 7] = [
    "Battlefield",
    "Stack",
    "Hand",
    "Library",
    "Graveyard",
    "Exile",
    "Command",
];
const YOURS: &str = r#"{"AnyOf":[{"ControlledBy":"You"},{"OwnedBy":"You"}]},{"AnyOf":[{"ControlledBy":"You"},{"Not":{"In":"Battlefield"}}]}"#;

#[rstest]
#[case::every_type(
    YOURS,
    r#""AddAllCreatureTypes""#,
    "Creatures you control are every creature type."
)]
#[case::others(
    r#""Other",{"AnyOf":[{"ControlledBy":"You"},{"OwnedBy":"You"}]},{"AnyOf":[{"ControlledBy":"You"},{"Not":{"In":"Battlefield"}}]}"#,
    r#"{"AddSubtype":"Assassin"}"#,
    "Other creatures you control are Assassins in addition to their other types."
)]
fn the_same_is_true_in_every_zone(#[case] who: &str, #[case] mods: &str, #[case] first: &str) {
    let written = wordings(&everywhere(who, &ZONES, mods));
    let said = format!(
        "{first} The same is true for creature spells you control and creature cards you own that aren't on the battlefield."
    );
    assert!(written.contains(&said), "{written:?}");
    for zones in [&ZONES[..1], &ZONES[..6]] {
        let written = wordings(&everywhere(who, zones, mods));
        assert!(!written.contains(&said), "{zones:?}: {written:?}");
    }
}
