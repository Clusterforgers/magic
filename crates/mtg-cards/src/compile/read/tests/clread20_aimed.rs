//! Goal: a target another sentence chose is named again as printed ("that permanent or player" after "Choose any
//! target.") and a cost that is less if it targets something is written with what it must target; another number, zone,
//! quality, player or target in the clause or in the data is refused, and so is a clause without the choice.
use rstest::rstest;

use super::*;

/// A part of a text and what stands there in a near miss.
type Swaps<'a> = &'a [(&'a str, &'a str)];

#[rstest]
#[case::the_controllers_graveyard(
    r#"{"CostModifier":{"applies_to":["This",{"Targeting":[{"Type":"Creature"},{"Test":{"left":{"Count":[{"In":"Graveyard"},{"OwnedBy":{"ControllerOf":"Candidate"}}]},"op":"Ge","right":8}}]}],"change":"Reduce","mana":"{3}"}}"#,
    "This spell costs {3} less to cast if it targets a creature whose controller has eight or more cards in their graveyard.",
    &[
        ("{3}", "{2}"),
        ("less", "more"),
        ("creature", "permanent"),
        ("controller", "owner"),
        ("eight or more", "seven or more"),
        ("or more", "or fewer"),
        ("in their graveyard", "in hand"),
        (" whose controller has eight or more cards in their graveyard", ""),
    ],
    &[
        (r#""Ge""#, r#""Le""#),
        (r#""Graveyard""#, r#""Exile""#),
        (r#""ControllerOf""#, r#""OwnerOf""#),
        (r#"{"ControllerOf":"Candidate"}"#, r#""You""#),
        (r#"{"In":"Graveyard"},"#, r#"{"In":"Graveyard"},{"Type":"Creature"},"#),
    ],
)]
#[case::the_controllers_hand(
    r#"{"CostModifier":{"applies_to":["This",{"Targeting":[{"Type":"Creature"},{"Test":{"left":{"Count":[{"In":"Hand"},{"OwnedBy":{"ControllerOf":"Candidate"}}]},"op":"Ge","right":4}}]}],"change":"Increase","mana":"{1}"}}"#,
    "This spell costs {1} more to cast if it targets a creature whose controller has four or more cards in hand.",
    &[("in hand", "in their graveyard"), ("more to cast", "less to cast")],
    &[(r#""Hand""#, r#""Graveyard""#)],
)]
#[case::a_card_of_a_graveyard(
    r#"{"CostModifier":{"applies_to":["This",{"Targeting":[{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"Le","to":3}},{"In":"Graveyard"}]}],"change":"Reduce","mana":"{2}"}}"#,
    "This spell costs {2} less to cast if it targets a creature card with mana value 3 or less.",
    &[
        ("creature card", "creature"),
        ("creature card", "artifact card"),
        ("3 or less", "4 or less"),
        ("3 or less", "3 or greater"),
        (" with mana value 3 or less", ""),
    ],
    &[
        (r#",{"In":"Graveyard"}"#, ""),
        (r#"{"In":"Graveyard"}"#, r#"{"In":"Graveyard"},{"OwnedBy":"You"}"#),
        (r#"{"In":"Graveyard"}"#, r#"{"In":"Exile"}"#),
    ],
)]
#[case::an_equip_ability(
    r#"{"CostModifier":{"applies_to":["This"],"change":"Reduce","mana":"{2}","activating":"Equip","targeting":[{"Type":"Creature"},"Colorless"]}}"#,
    "This Equipment's equip ability costs {2} less to activate if it targets a colorless creature.",
    &[
        ("{2}", "{1}"),
        ("less", "more"),
        ("colorless", "legendary"),
        ("activate", "cast"),
        ("equip ability costs", "activated abilities cost"),
        (" if it targets a colorless creature", ""),
    ],
    &[
        (r#""Equip""#, r#""Any""#),
        (r#"["This"]"#, r#"[{"Subtype":"Equipment"},{"ControlledBy":"You"}]"#),
        (r#","Colorless""#, ""),
        (r#""mana":"{2}""#, r#""mana":"{2}","least":1"#),
    ],
)]
#[case::the_first_nonland_card(
    r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"RevealUntil":{"filter":[{"Not":{"Type":"Land"}}],"as":"found","revealed_as":"seen"}},{"DealDamage":{"to":{"Target":0},"amount":{"Stat":{"of":{"Bound":"found"},"stat":"ManaValue"}}}},{"Move":{"what":{"Bound":"seen"},"to":{"Library":{"place":"Bottom","order":"Chosen"}}}}]}}"#,
    "Choose any target. Reveal cards from the top of your library until you reveal a nonland card. ~ deals damage equal to that card's mana value to that permanent or player. Put the revealed cards on the bottom of your library in any order.",
    &[
        ("Choose any target. ", ""),
        ("any target", "target creature"),
        ("that permanent or player", "that player"),
        ("that permanent or player", "you"),
        ("mana value", "power"),
        ("bottom", "top"),
    ],
    &[
        (r#""AnyTarget""#, r#"{"Object":[{"Type":"Creature"}]}"#),
        (r#""AnyTarget"}"#, r#""AnyTarget","bounds":{"min":0,"max":1}}"#),
        (r#""AnyTarget"}"#, r#""AnyTarget"},{"what":"AnyTarget"}"#),
        (r#""to":{"Target":0}"#, r#""to":"You""#),
        (r#""ManaValue""#, r#""Power""#),
    ],
)]
#[case::the_top_card(
    r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"Scry":{"count":3}},{"LookAtTop":{"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"DealDamage":{"to":{"Target":0},"amount":{"Stat":{"of":{"Bound":"top"},"stat":"ManaValue"}}}}]}}"#,
    "Choose any target. Scry 3, then reveal the top card of your library. ~ deals damage equal to that card's mana value to that permanent or player.",
    &[
        ("Scry 3", "Scry 2"),
        ("that permanent or player", "each player"),
        ("top card", "bottom card"),
    ],
    &[(r#""to":{"Target":0}"#, r#""to":"Opponents""#)],
)]
fn clread20_what_is_aimed_at(
    #[case] json: &str,
    #[case] clause: &str,
    #[case] texts: Swaps,
    #[case] data: Swaps,
) {
    let ability = |json: &str| serde_json::from_str::<Ability>(json).unwrap();
    assert!(clx_says(&ability(json), clause), "refused: {clause}");
    for (from, to) in texts {
        let near = clause.replacen(from, to, 1);
        assert_ne!(near, clause, "{from}");
        assert!(!clx_says(&ability(json), &near), "accepted: {near}");
    }
    for (from, to) in data {
        let near = json.replacen(from, to, 1);
        assert_ne!(near, json, "{from}");
        assert!(!clx_says(&ability(&near), clause), "accepted: {near}");
    }
}
