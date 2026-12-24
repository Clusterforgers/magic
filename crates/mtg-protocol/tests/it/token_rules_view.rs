//! Goal: a token and an emblem without a printed card carry the words of their triggered and static abilities for every viewer, keywords and activated abilities stay in their own fields, and a printed card carries none, so a client can say what such an object does.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_engine::object::ObjectKind;
use mtg_protocol::{ObjectView, StateView};
use mtg_testkit::cards::{free_creature, instant, island};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

const DIES: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Draw":{}}]}}"#;
const ENTERS: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"GainLife":{"amount":2}}]}}"#;
const DRAIN: &str = r#"{"Triggered":{"when":{"Drew":{}},"effects":[{"LoseLife":{"amount":2}}]}}"#;
const ANTHEM: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#;
const FLYING: &str = r#"{"Keyword":"Flying"}"#;
const TAPS: &str = r#"{"Activated":{"cost":["Tap"],"effects":[{"GainLife":{"amount":1}}]}}"#;

/// An instant for `{U}` with one effect.
fn spell(effect: &str) -> Arc<CardDefinition> {
    let rules: Ability =
        serde_json::from_str(&format!(r#"{{"Spell":{{"effects":[{effect}]}}}}"#)).unwrap();
    Arc::new(Arc::unwrap_or_clone(instant("Gift", 0, &[Color::Blue])).with_rules(rules))
}

fn token(abilities: &str) -> String {
    format!(
        r#"{{"CreateToken":{{"token":{{"Custom":{{"name":"Imp","types":["Creature"],"power":1,"toughness":1,"abilities":[{abilities}]}}}}}}}}"#
    )
}

fn emblem(abilities: &str) -> String {
    format!(r#"{{"CreateEmblem":{{"who":"You","abilities":[{abilities}]}}}}"#)
}

/// What each viewer (two seats and a spectator) sees once seat 0 has cast a spell with `effect`.
fn views_after(effect: &str) -> [StateView; 3] {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .hand(0, [spell(effect)])
            .battlefield(0, [ready(island()), ready(free_creature("Bear", 2, 2))]),
    )
    .unwrap();
    driver.cast("Gift").unwrap();
    while !(driver.state().stack().is_empty() && driver.state().resolving().is_none()) {
        driver.answer_passively().unwrap();
    }
    let state = driver.state();
    [
        StateView::for_player(state, PlayerId(0)),
        StateView::for_player(state, PlayerId(1)),
        StateView::for_spectator(state),
    ]
}

#[rstest]
#[case::a_death(token(DIES), &["When this token dies, draw a card."])]
#[case::two_lines(
    token(&format!("{ANTHEM},{DIES}")),
    &["Creatures you control get +1/+1.", "When this token dies, draw a card."]
)]
#[case::beside_a_keyword_and_an_activated_ability(
    token(&format!("{FLYING},{ENTERS},{TAPS}")),
    &["When this token enters, you gain 2 life."]
)]
#[case::a_keyword_alone(token(FLYING), &[])]
#[case::nothing(token(""), &[])]
#[case::an_emblem(emblem(DRAIN), &["Whenever a player draws a card, you lose 2 life."])]
#[case::an_emblem_of_two(
    emblem(&format!("{ANTHEM},{DRAIN}")),
    &["Creatures you control get +1/+1.", "Whenever a player draws a card, you lose 2 life."]
)]
fn it_says_what_it_does(#[case] effect: String, #[case] expected: &[&str]) {
    for view in views_after(&effect) {
        let made: Vec<&ObjectView> = view
            .objects
            .iter()
            .filter(|object| matches!(object.kind, ObjectKind::Token | ObjectKind::Emblem))
            .collect();
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].token_rules, expected);
        for card in view.objects.iter().filter(|o| o.kind == ObjectKind::Card) {
            let sent = serde_json::to_value(card).unwrap();
            assert!(sent.get("token_rules").is_none(), "{sent}");
        }
    }
}
