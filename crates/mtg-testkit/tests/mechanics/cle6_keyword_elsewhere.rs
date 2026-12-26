//! Goal: a keyword cards have while they aren't on the battlefield (Teferi, Mage of Zhalfir: "creature cards you own that
//! aren't on the battlefield have flash") is theirs: a creature card is cast at instant speed from the hand and suspended
//! then too, a sorcery is not, a card of another player and a creature on the battlefield have nothing, and it ends with
//! its source.
#![allow(clippy::unwrap_used)]

use mtg_cards::keyword::Keyword;
use mtg_core::color::Color;
use mtg_engine::decision::DecisionKind;
use mtg_engine::keywords::keywords_of;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::creature;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_card, cle_lands};
use crate::common::pid;

/// Seat 0 in its own end step (`step`) with a creature, a suspend creature and a sorcery in hand.
fn table(seats: usize, teferi: bool) -> Driver {
    let bear = || creature("Bear", 1, &[Color::Green], 2, 2);
    let mut board = cle_lands(2);
    board.push(ready(creature("Old Bear", 1, &[Color::Green], 2, 2)));
    if teferi {
        board.push(ready(cle_card("teferi_mage_of_zhalfir")));
    }
    let scenario = Scenario::new(seats)
        .at(1, 0, Step::End)
        .hand(
            0,
            [
                bear(),
                card("Durkwood Baloth").unwrap(),
                card("Harmonize").unwrap(),
            ],
        )
        .hand(1, [bear()])
        .graveyard(0, [bear()])
        .battlefield(0, board);
    Driver::from_scenario(scenario).unwrap()
}

/// The names of the cards in seat 0's hand it may cast or suspend now.
fn offered(driver: &Driver) -> Vec<String> {
    let DecisionKind::Priority(options) = &driver.decision().unwrap().kind else {
        panic!("no priority");
    };
    let mut names: Vec<String> = options
        .castable
        .iter()
        .map(|id| driver.state().object(*id).unwrap().card().name.clone())
        .collect();
    names.sort();
    names
}

/// How many cards seat 0 may suspend now.
fn suspendable(driver: &Driver) -> usize {
    match &driver.decision().unwrap().kind {
        DecisionKind::Priority(options) => options.suspendable.len(),
        _ => 0,
    }
}

#[rstest]
#[case::with_it(true, &["Bear", "Durkwood Baloth"], 1)]
#[case::without_it(false, &[], 0)]
fn cle6_creature_cards_are_played_at_instant_speed(
    #[case] teferi: bool,
    #[case] names: &[&str],
    #[case] suspended: usize,
    #[values(2, 3)] seats: usize,
) {
    let driver = table(seats, teferi);
    assert_eq!(offered(&driver), names);
    assert_eq!(suspendable(&driver), suspended);
}

#[rstest]
fn cle6_only_own_creature_cards_off_the_battlefield_have_it(
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, true);
    let flash = |driver: &Driver, zone: Zone, name: &str| {
        let state = driver.state();
        let named = |id: &&_| state.object(**id).unwrap().card().name == name;
        let id = *state.zone(zone).iter().find(named).unwrap();
        keywords_of(state, id).contains(&&Keyword::Flash)
    };
    let held = [
        (Zone::Hand(pid(0)), "Bear", true),
        (Zone::Graveyard(pid(0)), "Bear", true),
        (Zone::Hand(pid(0)), "Harmonize", false),
        (Zone::Hand(pid(1)), "Bear", false),
        (Zone::Battlefield, "Old Bear", false),
    ];
    for (zone, name, want) in held {
        assert_eq!(flash(&driver, zone, name), want, "{name} in {zone:?}");
    }
    // On the stack it still has it; as a permanent it does not.
    driver.begin_cast("Bear")?;
    while !matches!(driver.decision()?.kind, DecisionKind::Priority(_)) {
        crate::common::cle_cards::cle_answer(&mut driver)?;
    }
    let spell = *driver.state().stack().last().unwrap();
    assert!(keywords_of(driver.state(), spell).contains(&&Keyword::Flash));
    crate::common::cle_cards::cle_settle(&mut driver)?;
    assert!(!flash(&driver, Zone::Battlefield, "Bear"));
    // It ends with its source.
    let teferi = driver.id_of("Teferi, Mage of Zhalfir")?;
    driver.manual(mtg_engine::manual::ManualAction::Move {
        object: teferi,
        to: mtg_engine::manual::ManualZone::Graveyard,
    })?;
    assert!(!flash(&driver, Zone::Graveyard(pid(0)), "Bear"));
    Ok(())
}
