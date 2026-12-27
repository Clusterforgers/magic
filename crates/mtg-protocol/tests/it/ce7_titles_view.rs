//! Goal: a trigger of a title that no card has (the monarch's draw and the change of the title, the raise of the speed, the initiative) stands on the stack before every seat and a spectator with the name of the title and its words, and the view reads back from its JSON.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::choose::Target;
use mtg_engine::object::ObjectKind;
use mtg_engine::turn::Step;
use mtg_protocol::StateView;
use mtg_testkit::cards::{burn, cost, free_creature, island, monarcher, mountain};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

fn racer() -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new("Racer")
            .with_type(CardType::Creature)
            .with_power_toughness(1, 1)
            .with_rules(Ability::Keyword(Keyword::StartYourEngines)),
    )
}

fn initiative() -> Arc<CardDefinition> {
    let taken = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"TakeInitiative":{}}]}}"#;
    Arc::new(
        CardDefinition::new("Herald")
            .with_type(CardType::Creature)
            .with_mana_cost(cost(1, &[]))
            .with_power_toughness(1, 1)
            .with_rules(serde_json::from_str(taken).unwrap()),
    )
}

fn resolve(driver: &mut Driver) {
    while !driver.state().stack().is_empty() {
        driver.pass().unwrap();
    }
}

#[derive(Debug, Clone, Copy)]
enum Title {
    MonarchDraws,
    MonarchHit,
    Speed,
    Initiative,
}

/// The game with the trigger of the title on the stack.
fn waiting(title: Title, seats: usize) -> Driver {
    let mut own = vec![ready(mountain()), ready(island()), ready(mountain())];
    if matches!(title, Title::Speed) {
        own.push(ready(racer()));
    }
    let scenario = Scenario::new(seats)
        .hand(0, [monarcher("Crown"), burn("Bolt", 3), initiative()])
        .battlefield(0, own)
        .battlefield(1, [ready(free_creature("Raider", 2, 2))]);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    match title {
        Title::MonarchDraws => {
            driver.cast("Crown").unwrap();
            resolve(&mut driver);
            driver.idle_until(1, Step::End).unwrap();
        }
        Title::MonarchHit => {
            driver.cast("Crown").unwrap();
            resolve(&mut driver);
            driver.idle_until(2, Step::DeclareAttackers).unwrap();
            driver.attack(&[("Raider", 0)]).unwrap();
            driver.idle_until(2, Step::CombatDamage).unwrap();
        }
        Title::Speed => {
            driver
                .cast_at("Bolt", &[Target::Player(PlayerId(1))])
                .unwrap();
            resolve_one(&mut driver);
        }
        Title::Initiative => {
            driver.cast("Herald").unwrap();
            resolve_one(&mut driver);
            resolve_one(&mut driver);
        }
    }
    driver
}

/// Passes until the top of the stack is gone.
fn resolve_one(driver: &mut Driver) {
    let top = driver.state().stack().last().copied();
    while top.is_some_and(|id| driver.state().stack().contains(&id)) {
        driver.pass().unwrap();
    }
}

#[rstest]
#[case::the_monarch_draws(Title::MonarchDraws, "The Monarch", "draw a card")]
#[case::the_monarch_is_hit(Title::MonarchHit, "The Monarch", "becomes the monarch")]
#[case::the_speed_rises(Title::Speed, "Speed", "speed")]
#[case::the_initiative(Title::Initiative, "The Initiative", "ventures into")]
fn every_seat_sees_the_trigger_with_its_name_and_words(
    #[case] title: Title,
    #[case] name: &str,
    #[case] words: &str,
    #[values(2, 4)] seats: usize,
) {
    let driver = waiting(title, seats);
    let [ability] = driver.state().stack() else {
        panic!("one ability waits: {:?}", driver.state().stack());
    };
    let views = (0..seats)
        .map(|seat| StateView::for_player(driver.state(), PlayerId::from_index(seat)))
        .chain([StateView::for_spectator(driver.state())]);
    for view in views {
        let shown = view.objects.iter().find(|o| o.id == *ability).unwrap();
        assert_eq!(shown.kind, ObjectKind::Ability);
        assert_eq!(shown.name, name);
        let text = shown.rules_text.as_deref().unwrap_or_default();
        assert!(text.to_lowercase().contains(words), "{text:?}");
        let json = serde_json::to_string(&view).unwrap();
        assert_eq!(serde_json::from_str::<StateView>(&json).unwrap(), view);
    }
}
