//! Goal: choices of modes whose modes add a cost (Spree, Tiered, Escalate) or that widen while a condition holds, and a player's exile of cards they choose (mo1), read into the DSL as the cards mean them (CR 700.2, 702.120, 702.172, 702.183) and write back as the same text; a near miss stays unread.
use rstest::rstest;

use super::*;

/// The JSON of a spell that is one choice of modes with the header fields given.
fn modal(fields: &str, modes: &str) -> String {
    format!(r#"{{"Spell":{{"effects":[{{"Modal":{{{fields}"modes":{modes}}}}}]}}}}"#)
}

const TWO: &str = r#"[{"effects":[{"Draw":{}}]},{"effects":[{"GainLife":{"amount":2}}]}]"#;
const THREE: &str = r#"[{"effects":[{"Draw":{}}]},{"effects":[{"GainLife":{"amount":2}}]},{"effects":[{"Draw":{"count":2}}]}]"#;

/// A choice of one that widens while the condition holds: the fewest and the most, each `then` while it holds.
fn widened(condition: &str, least: i32, most: i32) -> String {
    let when = |then: i32| {
        format!(r#"{{"When":{{"condition":{condition},"then":{then},"otherwise":1}}}}"#)
    };
    let min = if least == 1 {
        "1".to_owned()
    } else {
        when(least)
    };
    format!(r#""choose":{{"min":{min},"max":{}}},"#, when(most))
}

#[rstest]
#[case::spree(
    "Spree\n+ {1} \u{2014} Draw a card.\n+ {2}{R} \u{2014} You gain 2 life.",
    modal(r#""choose":{"min":1,"max":2},"mode_costs":["{1}","{2}{R}"],"#, TWO)
)]
#[case::spree_of_three(
    "Spree\n+ {1} \u{2014} Draw a card.\n+ {G} \u{2014} You gain 2 life.\n+ {3} \u{2014} Draw two cards.",
    modal(
        r#""choose":{"min":1,"max":3},"mode_costs":["{1}","{G}","{3}"],"#,
        THREE
    )
)]
#[case::tiered(
    "Tiered\n\u{2022} Small \u{2014} {0} \u{2014} Draw a card.\n\u{2022} Big \u{2014} {3}{U} \u{2014} You gain 2 life.",
    modal(
        r#""mode_costs":["{0}","{3}{U}"],"#,
        r#"[{"label":"Small","effects":[{"Draw":{}}]},{"label":"Big","effects":[{"GainLife":{"amount":2}}]}]"#
    )
)]
#[case::kicked_both(
    "Choose one. If this spell was kicked, choose both instead.\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
    modal(&widened(r#""Kicked""#, 2, 2), TWO)
)]
#[case::cost_paid_both(
    "Choose one. If this spell's additional cost was paid, choose both instead.\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
    modal(&widened(r#""AdditionalCostPaid""#, 2, 2), TWO)
)]
#[case::teamwork_both(
    "Choose one. If this spell was cast using teamwork, choose both instead.\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
    modal(&widened(r#""AdditionalCostPaid""#, 2, 2), TWO)
)]
#[case::kicked_any_number(
    "Choose one. If this spell was kicked, choose any number instead.\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.\n\u{2022} Draw two cards.",
    modal(&widened(r#""Kicked""#, 0, 3), THREE)
)]
#[case::kicked_one_or_more(
    "Choose one. If this spell was kicked, choose one or more instead.\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.\n\u{2022} Draw two cards.",
    modal(&widened(r#""Kicked""#, 1, 3), THREE)
)]
#[case::kicked_may_two(
    "Choose one. If this spell was kicked, you may choose two instead.\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.\n\u{2022} Draw two cards.",
    modal(&widened(r#""Kicked""#, 1, 2), THREE)
)]
#[case::exactly_13_life_may_both(
    "Choose one. If you have exactly 13 life, you may choose both instead.\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
    modal(
        &widened(r#"{"Compare":{"left":{"Life":"You"},"op":"Eq","right":13}}"#, 1, 2),
        TWO
    )
)]
fn modes_with_costs_and_widened_choices_read_and_write_back(
    #[case] text: &str,
    #[case] json: String,
) {
    reads_as(text, ClauseKind::Modal, false, &json);
}

#[rstest]
#[case::creature_they_control(
    "Target opponent exiles a creature they control.",
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Choose":{"who":{"Target":0},"from":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]},"as":"exiled_card"}},{"Exile":{"what":{"Bound":"exiled_card"}}}]}}"#
)]
#[case::two_creatures_they_control(
    "Target player exiles two creatures they control.",
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Choose":{"who":{"Target":0},"from":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]},"count":{"min":2,"max":2},"as":"exiled_card"}},{"Exile":{"what":{"Bound":"exiled_card"}}}]}}"#
)]
#[case::two_cards_from_hand(
    "Target opponent exiles two cards from their hand.",
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Choose":{"who":{"Target":0},"from":{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]},"count":{"min":2,"max":2},"as":"exiled_card"}},{"Exile":{"what":{"Bound":"exiled_card"}}}]}}"#
)]
#[case::a_card_from_graveyard(
    "Target player exiles a card from their graveyard.",
    r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Choose":{"who":{"Target":0},"from":{"Each":[{"In":"Graveyard"},{"OwnedBy":{"Target":0}}]},"as":"exiled_card"}},{"Exile":{"what":{"Bound":"exiled_card"}}}]}}"#
)]
fn a_player_exiles_what_they_choose(#[case] text: &str, #[case] json: &str) {
    reads_as(text, ClauseKind::Spell, false, json);
}

#[rstest]
#[case::spree_of_one("Spree\n+ {1} \u{2014} Draw a card.", ClauseKind::Modal)]
#[case::tiered_without_names(
    "Tiered\n\u{2022} {0} \u{2014} Draw a card.\n\u{2022} {3} \u{2014} You gain 2 life.",
    ClauseKind::Modal
)]
#[case::widened_past_the_modes(
    "Choose one. If this spell was kicked, choose three instead.\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
    ClauseKind::Modal
)]
#[case::thirteen_life_without_exactly(
    "Choose one. If you have 13 life, you may choose both instead.\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
    ClauseKind::Modal
)]
#[case::exiles_without_a_controller("Target opponent exiles a creature.", ClauseKind::Spell)]
#[case::exiles_what_they_own("Target opponent exiles a creature they own.", ClauseKind::Spell)]
fn a_near_miss_stays_unread(#[case] text: &str, #[case] kind: ClauseKind) {
    assert_eq!(clause(text, kind, false), None, "{text}");
}

/// Escalate's cost is its own keyword line: the modes are worded as without it, and a cost the modes add stays unwritten
/// when they say no cost a card prints.
#[rstest]
#[case::escalate(
    modal(r#""choose":{"min":1,"max":2},"extra_mode_cost":"{1}","#, TWO),
    "Choose one or both \u{2014}\n\u{2022} Draw a card.\n\u{2022} You gain 2 life"
)]
#[case::spree_of_some(
    modal(r#""choose":{"min":1,"max":1},"mode_costs":["{1}","{2}"],"#, TWO),
    ""
)]
#[case::spree_with_other_costs(
    modal(r#""choose":{"min":1,"max":2},"mode_costs":["{1}",["Tap"]],"#, TWO),
    ""
)]
fn mode_costs_write_only_as_printed(#[case] json: String, #[case] wanted: &str) {
    let written = written_variants(&ability(&json));
    if wanted.is_empty() {
        assert!(written.is_empty(), "{written:?}");
    } else {
        assert!(
            written
                .iter()
                .any(|text| text.trim_end_matches('.') == wanted),
            "{written:?}"
        );
    }
}

/// A widened choice is written with its header or not at all: a condition the writers have no words for never leaves
/// the bullets without one.
#[test]
fn a_widened_choice_always_has_its_header() {
    let json = modal(
        &widened(
            r#"{"Compare":{"left":{"Life":"You"},"op":"Gt","right":13}}"#,
            1,
            2,
        ),
        TWO,
    );
    for text in written_variants(&ability(&json)) {
        assert!(text.starts_with("Choose one. If "), "{text}");
    }
}

/// An X colored by its cost may be said after each mode of a choice (Atalya, Samite Master) as well as once at the end.
#[test]
fn a_colored_x_is_said_after_each_mode() {
    let json = r#"{"Activated":{"cost":[{"Mana":"{X}"},"Tap",{"XColor":"White"}],"effects":[{"Modal":{"modes":[{"effects":[{"GainLife":{"amount":"X"}}]},{"effects":[{"Draw":{"count":"X"}}]}]}}]}}"#;
    let written = written_variants(&ability(json));
    let each = "{X}, {T}: Choose one \u{2014}\n\u{2022} You gain X life. Spend only white mana on X.\n\u{2022} Draw X cards. Spend only white mana on X.";
    assert!(written.iter().any(|text| text == each), "{written:?}");
}

/// The JSON of each ability an instant with this text compiles to.
fn instant(text: &str) -> Vec<String> {
    let printed = crate::support::PrintedCard {
        layout: String::new(),
        oracle_id: "4457ed35-7c10-48c8-9776-456485fdf070".into(),
        name: "Test Charm".into(),
        keywords: vec![],
        faces: vec![crate::support::PrintedFace {
            name: "Test Charm".into(),
            type_line: "Instant".into(),
            mana_cost: "{G}".into(),
            oracle_text: text.into(),
            ..crate::support::PrintedFace::default()
        }],
    };
    let card = crate::compile::compile(&printed).card.expect("a card");
    card.faces[0]
        .abilities
        .iter()
        .map(|ability| serde_json::to_string(ability).expect("JSON"))
        .collect()
}

/// Escalate's line reads into the one choice of several modes as the cost of each mode beyond the first; a choice of
/// one has no mode beyond the first, so the line stays unread.
#[rstest]
#[case::mana(
    "Escalate {1}{G} (Pay this cost for each mode chosen beyond the first.)\nChoose one or both \u{2014}\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
    Some(r#""extra_mode_cost":"{1}{G}""#)
)]
#[case::discard(
    "Escalate\u{2014}Discard a card. (Pay this cost for each mode chosen beyond the first.)\nChoose one or more \u{2014}\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.\n\u{2022} Draw two cards.",
    Some(r#""extra_mode_cost":[{"Discard":{}}]"#)
)]
#[case::one_mode_only(
    "Escalate {1}\nChoose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
    None
)]
fn escalate_reads_into_the_modes(#[case] text: &str, #[case] cost: Option<&str>) {
    let abilities = instant(text);
    match cost {
        Some(cost) => {
            assert_eq!(abilities.len(), 1, "{abilities:?}");
            assert!(abilities[0].contains(cost), "{abilities:?}");
        }
        None => assert!(
            abilities.iter().any(|json| json.contains("Manual")),
            "{abilities:?}"
        ),
    }
}

/// A choice widened when the spell's additional cost was paid reads only beside a cost the card offers.
#[rstest]
#[case::unread_cost(
    "As an additional cost to cast this spell, you may blight 2. (You may put two -1/-1 counters on a creature you control.)\nChoose one. If this spell's additional cost was paid, choose both instead.\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
    false
)]
#[case::teamwork(
    "Teamwork 3 (As an additional cost to cast this spell, you may tap any number of creatures you control with total power 3 or more.)\nChoose one. If this spell was cast using teamwork, choose both instead.\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
    true
)]
fn a_paid_widening_needs_the_cost(#[case] text: &str, #[case] read: bool) {
    let abilities = instant(text);
    let modal = abilities
        .iter()
        .any(|json| json.contains("AdditionalCostPaid"));
    assert_eq!(modal, read, "{abilities:?}");
}
