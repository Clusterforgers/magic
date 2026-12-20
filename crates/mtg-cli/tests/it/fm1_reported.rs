//! Goal: the cards players marked to fix play as their Oracle text and rulings say, at two to four seats: Dance with Calamity exiles as many cards as its caster chooses, past any fixed cap, and casts them free only while their total mana value is 13 or less; War Room's life payment is its controller's commander color count; Tibalt's Trickery offers a nonland card with another name than the spell it counters.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::color::Color::{self, Black, Blue, Green, Red, White};
use mtg_core::ids::PlayerId;
use mtg_engine::choose::{CardsChoice, Target, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, Unplayable, Why};
use mtg_engine::format::Commander;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{creature, free_creature, island, mountain, wastes};
use mtg_testkit::commander_cards::legend;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::fb27_reported::{draft, settle};

/// The definition of the draft `slug` with no fallback to the table: a resolution that fails fails the test.
fn strict(slug: &str) -> Arc<CardDefinition> {
    let mut definition = (*draft(slug)).clone();
    definition.read = false;
    Arc::new(definition)
}

/// The names of the cards in `zone`.
fn names(driver: &Driver, zone: Zone) -> Vec<String> {
    driver
        .state()
        .zone(zone)
        .iter()
        .map(|id| driver.state().object(*id).unwrap().card().name.clone())
        .collect()
}

fn life(driver: &Driver, seat: usize) -> i32 {
    driver
        .state()
        .player(PlayerId::from_index(seat))
        .unwrap()
        .life()
}

/// Casts Dance with Calamity and answers its repeat `yes` times with yes, then no, every cast offer with yes and the
/// order of the casts with the first card offered.
fn dance(driver: &mut Driver, yes: usize) -> Result<usize, ScriptError> {
    driver.cast("Dance with Calamity")?;
    let mut asked = 0;
    for _ in 0..2000 {
        let decision = driver.decision()?.clone();
        match &decision.kind {
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => return Ok(asked),
            DecisionKind::YesNo(question) if !question.text.starts_with("Cast") => {
                asked += 1;
                driver.answer(Answer::YesNo(YesNoChoice(asked <= yes)))?;
            }
            DecisionKind::YesNo(_) => {
                driver.answer(Answer::YesNo(YesNoChoice(true)))?;
            }
            // The caster casts the cards one at a time in the order they choose (CR 608.2g): here as offered.
            DecisionKind::ChooseCards(options) => {
                let first = options.from.iter().copied().take(1).collect();
                driver.answer(Answer::ChooseCards(CardsChoice(first)))?;
            }
            _ => {
                driver.answer(Driver::passive_answer(&decision))?;
            }
        }
    }
    panic!("Dance with Calamity did not resolve");
}

/// Seat 0 casts Dance with Calamity over a library of creatures with the mana values `library`, top first.
fn dance_table(seats: usize, library: &[u32]) -> Scenario {
    let cards: Vec<Arc<CardDefinition>> = library
        .iter()
        .enumerate()
        .map(|(at, value)| creature(&format!("Card {at}"), *value, &[], 1, 1))
        .collect();
    Scenario::new(seats)
        .hand(0, [strict("dance_with_calamity")])
        .library(0, cards)
        .battlefield(0, (0..8).map(|_| ready(mountain())))
}

#[rstest]
#[case::none_exiled(&[3, 4, 2], 0, 0)]
#[case::three_under_thirteen(&[3, 4, 2, 5, 1], 3, 3)]
#[case::exactly_thirteen(&[6, 7], 2, 2)]
#[case::one_over_casts_none(&[7, 7], 2, 0)]
#[case::far_over_casts_none(&[6, 7, 9], 3, 0)]
fn dance_with_calamity_casts_the_exiled_cards_while_their_total_is_thirteen_or_less(
    #[values(2, 4)] seats: usize,
    #[case] library: &[u32],
    #[case] exiles: usize,
    #[case] cast: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(dance_table(seats, library))?;
    dance(&mut driver, exiles)?;
    let exiled = names(&driver, Zone::Exile).len();
    let creatures = names(&driver, Zone::Battlefield)
        .iter()
        .filter(|name| name.starts_with("Card "))
        .count();
    assert_eq!((exiled + creatures, creatures), (exiles, cast));
    Ok(())
}

#[rstest]
fn dance_with_calamity_repeats_as_long_as_its_caster_chooses(
    #[values(2, 4)] seats: usize,
    #[values(150)] lands: usize,
) -> Result<(), ScriptError> {
    let scenario = Scenario::new(seats)
        .hand(0, [strict("dance_with_calamity")])
        .library(0, vec![wastes(); lands])
        .battlefield(0, (0..8).map(|_| ready(mountain())));
    let mut driver = Driver::from_scenario(scenario)?;
    let asked = dance(&mut driver, usize::MAX)?;
    // Past the old cap of 100, until the library is empty; lands can't be cast and stay in exile.
    assert_eq!(names(&driver, Zone::Exile).len(), lands);
    assert_eq!(asked, lands);
    Ok(())
}

#[rstest]
#[case::colorless(&[], 40)]
#[case::one_color(&[Red], 39)]
#[case::three_colors(&[White, Blue, Black], 37)]
#[case::five_colors(&[White, Blue, Black, Red, Green], 35)]
fn war_room_costs_life_equal_to_the_commander_s_colors(
    #[values(2, 4)] seats: usize,
    #[case] colors: &[Color],
    #[case] after: i32,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(seats)
            .format(Arc::new(Commander))
            .commanders(0, [legend("Cmd", 1, colors, 2, 2)])
            .library(0, vec![island(); 5])
            .battlefield(
                0,
                [
                    ready(strict("war_room")),
                    ready(wastes()),
                    ready(wastes()),
                    ready(wastes()),
                ],
            ),
    )?;
    let hand = names(&driver, Zone::Hand(PlayerId::from_index(0))).len();
    driver.begin_ability("War Room", 0)?;
    driver.answer(Answer::PayMana(PayChoice::Auto))?;
    settle(&mut driver)?;
    assert_eq!(life(&driver, 0), after);
    assert_eq!(
        names(&driver, Zone::Hand(PlayerId::from_index(0))).len(),
        hand + 1
    );
    Ok(())
}

/// Without a commander of its controller's, War Room's draw is never offered, to a player or a bot, and says why; the
/// commanders of the other seats do not count (CR 903.4f).
#[rstest]
fn war_room_s_draw_is_not_offered_without_a_commander(
    #[values(2, 4)] seats: usize,
    #[values(false, true)] others_have_commanders: bool,
) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(seats)
        .library(0, vec![island(); 5])
        .battlefield(
            0,
            [
                ready(strict("war_room")),
                ready(wastes()),
                ready(wastes()),
                ready(wastes()),
            ],
        );
    if others_have_commanders {
        scenario = scenario.format(Arc::new(Commander));
        for seat in 1..seats {
            scenario = scenario.commanders(seat, [legend(&format!("Cmd {seat}"), 1, &[Red], 2, 2)]);
        }
    }
    let driver = Driver::from_scenario(scenario)?;
    assert_eq!(driver.offered_abilities("War Room")?, Vec::<usize>::new());
    let DecisionKind::Priority(options) = &driver.decision()?.kind else {
        panic!("seat 0 has priority");
    };
    let why: Vec<_> = options
        .inactive
        .iter()
        .filter(|inactive| {
            driver
                .state()
                .object(inactive.ability.object)
                .is_some_and(|object| object.card().name == "War Room")
        })
        .map(|inactive| (inactive.reason, inactive.why.clone()))
        .collect();
    assert_eq!(why, [(Unplayable::Cost, Some(Why::OtherCost))]);
    Ok(())
}

#[rstest]
fn tibalt_s_trickery_offers_a_nonland_card_with_another_name(
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let library = vec![
        mountain(),
        free_creature("Spell Ox", 2, 2),
        mountain(),
        free_creature("Spell Ox", 2, 2),
        free_creature("Elk", 3, 3),
        free_creature("Bear", 2, 2),
        mountain(),
        mountain(),
    ];
    let mut driver = Driver::from_scenario(
        Scenario::new(seats)
            .hand(0, [free_creature("Spell Ox", 2, 2)])
            .hand(1, [strict("tibalts_trickery")])
            .library(0, library)
            .battlefield(1, [ready(mountain()), ready(mountain())]),
    )?;
    driver.cast("Spell Ox")?;
    while driver.decision()?.player != PlayerId::from_index(1) {
        driver.pass()?;
    }
    let spell = driver.state().stack()[0];
    let ox = Target::Object(driver.state().object(spell).unwrap().reference());
    driver.cast_at("Tibalt's Trickery", &[ox])?;
    let mut offered = Vec::new();
    for _ in 0..200 {
        let decision = driver.decision()?.clone();
        match &decision.kind {
            DecisionKind::YesNo(question) if question.text.starts_with("Cast") => {
                offered.push(question.text.clone());
                driver.answer(Answer::YesNo(YesNoChoice(true)))?;
            }
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => break,
            _ => {
                driver.answer(Driver::passive_answer(&decision))?;
            }
        }
    }
    // One to three cards milled at random, then the exiling skips lands and the countered spell's name.
    assert_eq!(offered.len(), 1, "{offered:?}");
    assert!(offered[0].contains("Elk"), "{offered:?}");
    assert!(
        names(&driver, Zone::Battlefield)
            .iter()
            .any(|name| name == "Elk")
    );
    Ok(())
}
