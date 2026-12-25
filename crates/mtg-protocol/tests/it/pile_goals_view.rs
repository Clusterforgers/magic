//! Goal: how full a graveyard is for the cards that ask reaches every seat and a spectator for the cards on the table,
//! what a card in hand asks reaches its owner alone, and the field is left out while no card asks, at 2, 3 and 4 seats.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_protocol::StateView;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

/// An artifact whose ability can be activated only with `need` cards in its player's graveyard.
fn asker(need: u32) -> Arc<CardDefinition> {
    let rules: Ability = serde_json::from_str(&format!(
        r#"{{"Activated":{{"cost":[],"condition":{{"Compare":{{"left":{{"Count":[{{"In":"Graveyard"}},{{"OwnedBy":"You"}}]}},"op":"Ge","right":{need}}}}},"effects":[{{"GainLife":{{"amount":1}}}}]}}}}"#
    ))
    .unwrap();
    Arc::new(
        CardDefinition::new("Asker")
            .with_type(CardType::Artifact)
            .with_rules(rules),
    )
}

fn plain() -> Arc<CardDefinition> {
    Arc::new(CardDefinition::new("Plain").with_type(CardType::Artifact))
}

#[rstest]
fn a_card_in_hand_tells_its_owner_alone(#[values(2, 3, 4)] seats: usize) {
    let mut scenario = Scenario::new(seats)
        .battlefield(0, [ready(asker(7))])
        .hand(0, [asker(20)]);
    for n in 0..seats {
        scenario = scenario.library(n, (0..3).map(|_| plain()));
    }
    let driver = Driver::from_scenario(scenario).unwrap();
    let state = driver.state();
    let views = (0..seats)
        .map(|n| StateView::for_player(state, PlayerId::from_index(n)))
        .chain([StateView::for_spectator(state)]);
    for (viewer, view) in views.enumerate() {
        let needs: Vec<Vec<u32>> = view
            .table
            .players
            .iter()
            .map(|player| {
                player
                    .graveyard_goals
                    .iter()
                    .map(|goal| goal.need)
                    .collect()
            })
            .collect();
        let mut wanted = vec![vec![]; seats];
        wanted[0] = if viewer == 0 { vec![7, 20] } else { vec![7] };
        assert_eq!(needs, wanted, "viewer {viewer}");
        let text = serde_json::to_string(&view).unwrap();
        assert_eq!(
            text.matches("\"graveyard_goals\"").count(),
            1,
            "viewer {viewer}"
        );
    }
}
