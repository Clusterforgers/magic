//! Goal: a creature type chosen first and what is of it, the top card of another player's library, a pick from among the
//! top cards with the steps around it and a search of library and graveyard read back as printed, and near misses
//! (another name for the type, the wrong place for the rest, a pick that must be made, a reveal the rules leave out) don't.
use super::*;
use rstest::rstest;

/// Whether the writers word the ability of the JSON this way.
fn reads(json: &str, print: &str) -> bool {
    let ability: Ability = serde_json::from_str(json).expect("an ability");
    super::super::render::written_variants(&ability)
        .iter()
        .any(|text| super::super::tokens::same_written_text(text, print))
}

const DOMINANCE: &str = r#"{"Spell":{"effects":[{"ChooseValue":{"kind":"CreatureType","as":"chosen"}},{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"Not":{"ChosenAs":"chosen"}}]}}}]}}"#;
const DOMINANCE_TEXT: &str =
    "Choose a creature type. Destroy all creatures that aren't of the chosen type.";
const MELODY: &str = r#"{"Spell":{"effects":[{"ChooseValue":{"kind":"CreatureType","as":"chosen"}},{"Draw":{"count":{"Count":[{"ChosenAs":"chosen"},{"ControlledBy":"You"}]}}}]}}"#;
const MELODY_TEXT: &str =
    "Choose a creature type. Draw a card for each permanent you control of that type.";
const SELECTION: &str = r#"{"Activated":{"cost":"{1}","targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"ChooseValue":{"kind":{"CreatureTypeExcept":["Wall"]},"as":"chosen"}},{"Continuous":{"affected":{"Target":0},"mods":[{"SetCreatureTypesChosen":"chosen"}],"duration":"UntilEndOfTurn"}}]}}"#;
const SELECTION_TEXT: &str = "{1}: Choose a creature type other than Wall. Target creature becomes that type until end of turn.";

#[rstest]
#[case::not_of_it(DOMINANCE, DOMINANCE_TEXT, true)]
#[case::of_it_instead(
    DOMINANCE,
    "Choose a creature type. Destroy all creatures of the chosen type.",
    false
)]
#[case::another_name(&DOMINANCE.replace(r#""ChosenAs":"chosen""#, r#""ChosenAs":"other""#), DOMINANCE_TEXT, false)]
#[case::a_color(&DOMINANCE.replace(r#""CreatureType""#, r#""Color""#), DOMINANCE_TEXT, false)]
#[case::counted(MELODY, MELODY_TEXT, true)]
#[case::creatures_counted(
    MELODY,
    "Choose a creature type. Draw a card for each creature you control of that type.",
    false
)]
#[case::theirs_counted(&MELODY.replace(r#""You""#, r#""Opponents""#), MELODY_TEXT, false)]
#[case::but_one(SELECTION, SELECTION_TEXT, true)]
#[case::but_another(&SELECTION.replace("Wall", "Elf"), SELECTION_TEXT, false)]
fn rk4_a_chosen_creature_type(#[case] json: &str, #[case] print: &str, #[case] same: bool) {
    assert_eq!(reads(json, print), same);
}

const SPY: &str = r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"LookAtTop":{"who":{"Target":0},"as":"top"}},{"Choose":{"from":{"Bound":"top"},"count":{"min":0,"max":null},"as":"kept","rest_as":"rest"}},{"Move":{"what":{"Bound":"kept"},"to":"Graveyard"}},{"Move":{"what":{"Bound":"rest"},"to":{"Library":{"place":"Top"}}}}]}}"#;
const SPY_TEXT: &str =
    "Look at the top card of target player's library. You may put that card into their graveyard.";

#[rstest]
#[case::printed(SPY, true)]
#[case::must(&SPY.replace(r#""min":0,"max":null"#, r#""min":1,"max":1"#), false)]
#[case::opponent(&SPY.replace(r#""what":"Player""#, r#""what":"Opponent""#), false)]
#[case::rest_below(&SPY.replace(r#""place":"Top""#, r#""place":"Bottom""#), false)]
#[case::two(&SPY.replace(r#""as":"top""#, r#""count":2,"as":"top""#), false)]
fn rk4_the_top_card_of_a_library(#[case] json: &str, #[case] same: bool) {
    assert_eq!(reads(json, SPY_TEXT), same);
}

const PRANCER: &str = r#"{"Spell":{"effects":[{"LookAtTop":{"count":5,"as":"top"}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"AnyOf":[{"Type":"Creature"},{"Type":"Enchantment"}]}]},"count":{"min":0,"max":1},"as":"kept"}},{"Reveal":{"what":{"Bound":"kept"}}},{"Move":{"what":{"Bound":"kept"},"to":"Hand","as":"moved"}},{"Move":{"what":{"Bound":"top"},"to":{"Library":{"place":"Bottom","order":"Random"}}}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"moved"},"selector":[],"op":"Eq","right":0}},"then":[{"GainLife":{"amount":4}}]}}]}}"#;
const PRANCER_TEXT: &str = "Look at the top five cards of your library. You may reveal a creature or enchantment card from among them and put it into your hand. Put the rest on the bottom of your library in a random order. If you didn't put a card into your hand this way, you gain 4 life.";
const TOPPED: &str = r#"{"Spell":{"effects":[{"LookAtTop":{"count":3,"as":"top"}},{"Choose":{"from":{"Bound":"top"},"count":{"min":2,"max":2},"as":"kept","rest_as":"rest"}},{"Move":{"what":{"Bound":"kept"},"to":"Hand"}},{"Move":{"what":{"Bound":"rest"},"to":{"Library":{"place":"Bottom","order":"Chosen"}}}},{"LoseLife":{"amount":2}}]}}"#;
const TOPPED_TEXT: &str = "Look at the top three cards of your library. Put two of them into your hand and the rest on the bottom of your library in any order. You lose 2 life.";

#[rstest]
#[case::printed(PRANCER, PRANCER_TEXT, true)]
#[case::unshown(&PRANCER.replace(r#"{"Reveal":{"what":{"Bound":"kept"}}},"#, ""), PRANCER_TEXT, false)]
#[case::all_shown(&PRANCER.replace(r#"{"Reveal":{"what":{"Bound":"kept"}}}"#, r#"{"Reveal":{"what":{"Bound":"top"}}}"#), PRANCER_TEXT, false)]
#[case::must(&PRANCER.replace(r#""min":0"#, r#""min":1"#), PRANCER_TEXT, false)]
#[case::ordered(&PRANCER.replace("Random", "Chosen"), PRANCER_TEXT, false)]
#[case::when_taken(&PRANCER.replace(r#""op":"Eq""#, r#""op":"Ge""#), PRANCER_TEXT, false)]
#[case::other_pick(&PRANCER.replace(r#"{"Type":"Enchantment"}"#, r#"{"Type":"Artifact"}"#), PRANCER_TEXT, false)]
#[case::then_more(TOPPED, TOPPED_TEXT, true)]
#[case::up_to_two(&TOPPED.replace(r#""min":2"#, r#""min":0"#), TOPPED_TEXT, false)]
#[case::rest_on_top(&TOPPED.replace("Bottom", "Top"), TOPPED_TEXT, false)]
#[case::another_bound(&TOPPED.replace(r#"{"Move":{"what":{"Bound":"rest"}"#, r#"{"Move":{"what":{"Bound":"kept"}"#), TOPPED_TEXT, false)]
fn rk4_a_pick_from_among_the_top_cards(
    #[case] json: &str,
    #[case] print: &str,
    #[case] same: bool,
) {
    assert_eq!(reads(json, print), same);
}

const FINALE: &str = r#"{"Spell":{"effects":[{"Search":{"also":["Graveyard"],"filter":[{"Type":"Creature"},{"OwnedBy":"You"}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{}}}},{"If":{"condition":{"Searched":{"zone":"Library"}},"then":[{"Shuffle":{}}]}}]}}"#;
const FINALE_TEXT: &str = "Search your library and/or graveyard for a creature card and put it onto the battlefield. If you search your library this way, shuffle.";

#[rstest]
#[case::printed(FINALE, true)]
#[case::into_the_hand(&FINALE.replace(r#"{"Battlefield":{}}"#, r#""Hand""#), false)]
#[case::tapped(&FINALE.replace(r#"{"Battlefield":{}}"#, r#"{"Battlefield":{"tapped":true}}"#), false)]
#[case::library_alone(&FINALE.replace(r#""also":["Graveyard"],"#, ""), false)]
fn rk4_a_search_of_library_and_graveyard(#[case] json: &str, #[case] same: bool) {
    assert_eq!(reads(json, FINALE_TEXT), same);
}

#[test]
fn rk4_creatures_that_cannot_attack() {
    let json = r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"}]},"mods":["CantAttack"],"duration":"UntilEndOfTurn"}}]}}"#;
    assert!(reads(json, "Creatures can't attack this turn."));
    assert!(!reads(json, "Creatures can't block this turn."));
    assert!(!reads(
        json,
        "Creatures you control can't attack this turn."
    ));
}

const GIFT: &str = r#"{"Spell":{"effects":[{"LookAtTop":{"count":4,"as":"top"}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Type":"Creature"}]},"count":{"min":0,"max":1},"as":"one"}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Type":"Land"},{"Not":{"Is":{"Bound":"one"}}}]},"count":{"min":0,"max":1},"as":"two"}},{"Reveal":{"what":{"Bound":"one"}}},{"Reveal":{"what":{"Bound":"two"}}},{"Move":{"what":{"Union":[{"Bound":"one"},{"Bound":"two"}]},"to":"Hand"}},{"Move":{"what":{"Bound":"top"},"to":{"Library":{"place":"Bottom","order":"Chosen"}}}}]}}"#;
const GIFT_TEXT: &str = "Look at the top four cards of your library. You may reveal a creature card and/or a land card from among them and put the revealed cards into your hand. Put the rest on the bottom of your library in any order.";

#[rstest]
#[case::printed(GIFT, true)]
#[case::one_card_twice(&GIFT.replace(r#",{"Not":{"Is":{"Bound":"one"}}}"#, ""), false)]
#[case::one_unshown(&GIFT.replace(r#"{"Reveal":{"what":{"Bound":"two"}}},"#, ""), false)]
#[case::one_left(&GIFT.replace(r#"{"Union":[{"Bound":"one"},{"Bound":"two"}]}"#, r#"{"Bound":"one"}"#), false)]
#[case::one_after_the_other(&GIFT.replace(r#"{"Move":{"what":{"Union":[{"Bound":"one"},{"Bound":"two"}]},"to":"Hand"}}"#, r#"{"Move":{"what":{"Bound":"one"},"to":"Hand"}},{"Move":{"what":{"Bound":"two"},"to":"Hand"}}"#), false)]
fn rk4_one_card_of_each_kind(#[case] json: &str, #[case] same: bool) {
    assert_eq!(reads(json, GIFT_TEXT), same);
}

const ATLAS: &str = r#"{"Spell":{"effects":[{"May":{"effects":[{"LookAtTop":{"count":4,"as":"top"}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Type":"Land"}]},"count":{"min":0,"max":1},"as":"kept"}},{"Reveal":{"what":{"Bound":"kept"}}},{"Move":{"what":{"Bound":"kept"},"to":{"Library":{"place":"Top"}}}},{"Move":{"what":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Not":{"Is":{"Bound":"kept"}}}]},"to":{"Library":{"place":"Bottom","order":"Random"}}}}]}}]}}"#;
/// The cards of the look but the one kept.
const BUT_THE_KEPT: &str =
    r#"{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Not":{"Is":{"Bound":"kept"}}}]}"#;
const ATLAS_TEXT: &str = "You may look at the top four cards of your library. If you do, reveal up to one land card from among them, then put that card on top of your library and the rest on the bottom in a random order.";

#[rstest]
#[case::printed(ATLAS, true)]
// The cards looked at hold the one kept on top, which would go below with them.
#[case::all_below(&ATLAS.replace(BUT_THE_KEPT, r#"{"Bound":"top"}"#), false)]
// What the choice leaves are lands alone: a card of another kind would stay on top.
#[case::clread20_the_other_lands_below(
    &ATLAS.replace(r#""as":"kept"}"#, r#""as":"kept","rest_as":"rest"}"#).replace(BUT_THE_KEPT, r#"{"Bound":"rest"}"#),
    false
)]
#[case::must(&ATLAS.replace(r#""min":0"#, r#""min":1"#), false)]
fn rk4_a_look_you_may_take(#[case] json: &str, #[case] same: bool) {
    assert_eq!(reads(json, ATLAS_TEXT), same);
}

#[test]
fn rk4_a_type_named_once() {
    assert!(reads(
        DOMINANCE,
        "Destroy all creatures that aren't of the creature type of your choice."
    ));
    assert!(!reads(
        MELODY,
        "Destroy all creatures of the creature type of your choice."
    ));
}

const EDICT: &str = r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Sacrifice":{"who":{"Target":0},"filter":[{"Type":"Creature"},{"GreatestAmong":{"stat":"Power","group":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]}}]}}]}}"#;
const EDICT_TEXT: &str =
    "Target opponent sacrifices a creature with the greatest power among creatures they control.";
const DOOM: &str = r#"{"Spell":{"effects":[{"RepeatEach":{"over":"Opponents","as":"each","effects":[{"Choose":{"who":{"Bound":"each"},"from":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Bound":"each"}},{"GreatestAmong":{"stat":"Power","group":[{"Type":"Creature"},{"ControlledBy":{"Bound":"each"}}]}}]},"as":"card"}},{"Bind":{"what":{"Bound":"card"},"as":"picks","adds":true}}]}},{"Sacrifice":{"who":"EachPlayer","filter":[{"Is":{"Bound":"picks"}}],"count":{"Count":[{"Is":{"Bound":"picks"}}]}}}]}}"#;
const DOOM_TEXT: &str =
    "Each opponent sacrifices a creature with the greatest power among creatures they control.";
const HUNT: &str = r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Choose":{"who":{"Target":0},"from":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Target":0}},{"Compare":{"stat":"ManaValue","op":"Eq","to":{"Greatest":{"of":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}],"stat":"ManaValue"}}}}]},"as":"card"}},{"Exile":{"what":{"Bound":"card"}}}]}}"#;
const HUNT_TEXT: &str = "Target opponent exiles a creature they control with the greatest mana value among creatures they control.";
const DISCARD: &str = r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Discard":{"who":{"Target":0},"filter":[{"Compare":{"stat":"ManaValue","op":"Eq","to":{"Greatest":{"of":[{"OwnedBy":{"Target":0}},{"In":"Hand"}],"stat":"ManaValue"}}}}]}}]}}"#;
const DISCARD_TEXT: &str =
    "Target player discards a card with the greatest mana value among cards in their hand.";

#[rstest]
#[case::sacrificed(EDICT, EDICT_TEXT, true)]
#[case::greatest_of_all(&EDICT.replace(r#",{"ControlledBy":{"Target":0}}]"#, "]"), EDICT_TEXT, false)]
#[case::another_stat(&EDICT.replace("Power", "Toughness"), EDICT_TEXT, false)]
#[case::any(&EDICT.replace(r#""filter":[{"Type":"Creature"},"#, r#""filter":["#), EDICT_TEXT, false)]
#[case::each_opponent(DOOM, DOOM_TEXT, true)]
#[case::each_opponent_read_as_one(DOOM, EDICT_TEXT, false)]
#[case::you_choose(&DOOM.replace(r#""who":{"Bound":"each"},"#, ""), DOOM_TEXT, false)]
#[case::exiled(HUNT, HUNT_TEXT, true)]
#[case::least(&HUNT.replace(r#""op":"Eq""#, r#""op":"Le""#), HUNT_TEXT, false)]
#[case::discarded(DISCARD, DISCARD_TEXT, true)]
#[case::among_the_graveyard(&DISCARD.replace(r#""In":"Hand""#, r#""In":"Graveyard""#), DISCARD_TEXT, false)]
fn rk4_the_greatest_given_up(#[case] json: &str, #[case] print: &str, #[case] same: bool) {
    assert_eq!(reads(json, print), same);
}

const REEF: &str = r#"{"Spell":{"effects":[{"LookAtTop":{"as":"top"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"top"},"selector":[{"Type":"Land"}],"op":"Ge","right":1}},"then":[{"May":{"effects":[{"Move":{"what":{"Bound":"top"},"to":{"Battlefield":{"tapped":true}}}}]}}]}},{"Move":{"what":{"Each":[{"Is":{"Bound":"top"}},{"In":"Library"}]},"to":"Hand"}}]}}"#;
const REEF_TEXT: &str = "Look at the top card of your library. If it's a land card, you may put it onto the battlefield tapped. If you don't put the card onto the battlefield, put it into your hand.";
const ELSE: &str = r#"{"Spell":{"effects":[{"LookAtTop":{"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"Move":{"what":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Type":"Land"}]},"to":{"Battlefield":{}}}},{"Move":{"what":{"Bound":"top"},"to":"Hand"}}]}}"#;
const ELSE_TEXT: &str = "Reveal the top card of your library. If it's a land card, put it onto the battlefield. Otherwise, put it into your hand.";
const CULLER: &str = r#"{"Spell":{"effects":[{"LookAtTop":{"as":"top"}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Type":"Creature"}]},"count":{"min":0,"max":1},"as":"kept"}},{"Reveal":{"what":{"Bound":"kept"}}},{"Move":{"what":{"Bound":"kept"},"to":"Hand","as":"moved"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"moved"},"selector":[],"op":"Eq","right":0}},"then":[{"May":{"effects":[{"Move":{"what":{"Each":[{"In":"Library"},{"OwnedBy":"You"},"TopOfLibrary"]},"to":"Graveyard"}}]}}]}}]}}"#;
const CULLER_TEXT: &str = "Look at the top card of your library. If it's a creature card, you may reveal it and put it into your hand. If you don't put the card into your hand, you may put it into your graveyard.";
const DECEIVER: &str = r#"{"Spell":{"effects":[{"LookAtTop":{"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"top"},"selector":[{"Type":"Artifact"}],"op":"Ge","right":1}},"then":[{"Draw":{}}]}}]}}"#;
const DECEIVER_TEXT: &str =
    "Reveal the top card of your library. If it's an artifact card, draw a card.";

#[rstest]
#[case::may_put(REEF, REEF_TEXT, true)]
#[case::untapped(&REEF.replace(r#"{"tapped":true}"#, "{}"), REEF_TEXT, false)]
#[case::must_put(&REEF.replace(r#"{"May":{"effects":[{"Move":{"what":{"Bound":"top"},"to":{"Battlefield":{"tapped":true}}}}]}}"#, r#"{"Move":{"what":{"Bound":"top"},"to":{"Battlefield":{"tapped":true}}}}"#), REEF_TEXT, false)]
#[case::only_if_not_a_land(
    REEF,
    "Look at the top card of your library. If it's a land card, you may put it onto the battlefield tapped. Otherwise, put it into your hand.",
    false
)]
#[case::else_put(ELSE, ELSE_TEXT, true)]
#[case::unshown(&ELSE.replace(r#"{"Reveal":{"what":{"Bound":"top"}}},"#, ""), ELSE_TEXT, false)]
#[case::another_kind(&ELSE.replace("Land", "Creature"), ELSE_TEXT, false)]
#[case::may_take(CULLER, CULLER_TEXT, true)]
#[case::must_take(&CULLER.replace(r#""min":0"#, r#""min":1"#), CULLER_TEXT, false)]
#[case::if_taken(&CULLER.replace(r#""op":"Eq""#, r#""op":"Ge""#), CULLER_TEXT, false)]
#[case::must_bury(&CULLER.replace(r#"{"May":{"effects":["#, r#"{"If":{"condition":"YourTurn","then":["#), CULLER_TEXT, false)]
#[case::steps(DECEIVER, DECEIVER_TEXT, true)]
#[case::if_not(&DECEIVER.replace(r#""op":"Ge","right":1"#, r#""op":"Eq","right":0"#), DECEIVER_TEXT, false)]
fn rk4_the_top_card_of_a_kind(#[case] json: &str, #[case] print: &str, #[case] same: bool) {
    assert_eq!(reads(json, print), same);
}

const DRUID: &str = r#"{"Activated":{"cost":[{"Mana":"{G}"},"Tap"],"effects":[{"RevealUntil":{"filter":[{"Type":"Land"},{"Supertype":"Basic"}],"as":"found","revealed_as":"revealed2"}},{"Move":{"what":{"Bound":"found"},"to":"Hand"}},{"Move":{"what":{"Bound":"revealed2"},"to":"Graveyard"}}]}}"#;
const DRUID_TEXT: &str = "{G}, {T}: Reveal cards from the top of your library until you reveal a basic land card. Put that card into your hand and all other cards revealed this way into your graveyard.";

#[rstest]
#[case::printed(DRUID, true)]
#[case::rest_below(&DRUID.replace(r#""Graveyard""#, r#"{"Library":{"place":"Bottom","order":"Random"}}"#), false)]
#[case::none_kept(&DRUID.replace(r#"{"Move":{"what":{"Bound":"found"},"to":"Hand"}},"#, ""), false)]
fn rk4_the_rest_of_the_revealed_cards(#[case] json: &str, #[case] same: bool) {
    assert_eq!(reads(json, DRUID_TEXT), same);
}

const SPY_TWO: &str = r#"{"Spell":{"effects":[{"LookAtTop":{"count":2,"as":"top"}},{"Choose":{"from":{"Bound":"top"},"as":"kept","rest_as":"rest"}},{"Move":{"what":{"Bound":"kept"},"to":"Graveyard"}},{"Move":{"what":{"Bound":"rest"},"to":{"Library":{"place":"Top","order":"Chosen"}}}}]}}"#;
const SPY_TWO_TEXT: &str =
    "Look at the top two cards of your library. Put one of them into your graveyard.";
const HOUND: &str = r#"{"Spell":{"effects":[{"LookAtTop":{"count":2,"as":"top"}},{"Choose":{"from":{"Bound":"top"},"as":"kept","rest_as":"rest"}},{"Move":{"what":{"Bound":"kept"},"to":"Hand"}},{"Move":{"what":{"Bound":"rest"},"to":"Graveyard"}}]}}"#;
const HOUND_TEXT: &str = "Look at the top two cards of your library. Put one into your hand and the other into your graveyard.";

#[rstest]
#[case::stays_on_top(SPY_TWO, SPY_TWO_TEXT, true)]
#[case::goes_below(&SPY_TWO.replace(r#""Top""#, r#""Bottom""#), SPY_TWO_TEXT, false)]
#[case::two_left(&SPY_TWO.replace(r#""count":2"#, r#""count":3"#), "Look at the top three cards of your library. Put one of them into your graveyard.", false)]
#[case::other(HOUND, HOUND_TEXT, true)]
#[case::others(&HOUND.replace(r#""count":2"#, r#""count":3"#), "Look at the top three cards of your library. Put one into your hand and the other into your graveyard.", false)]
fn rk4_one_card_left(#[case] json: &str, #[case] print: &str, #[case] same: bool) {
    assert_eq!(reads(json, print), same);
}
