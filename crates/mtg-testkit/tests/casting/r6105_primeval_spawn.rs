//! Goal: when Primeval Spawn leaves the battlefield its controller exiles the top ten cards of their library and casts
//! any number of spells among them with total mana value 10 or less for free: one at a time, among those that fit what is
//! left of the total, at two to four seats; cast without paying mana it is exiled from the stack instead of entering; the
//! log replays to the live state.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::choose::{CardsChoice, YesNoChoice};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::replay;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{bear, island};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::pid;

/// The names of the permanents seat 0 controls.
fn r6105_mine(driver: &Driver, name: &str) -> usize {
    driver
        .state()
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| driver.state().object(*id))
        .filter(|object| object.controller() == pid(0) && object.card().name == name)
        .count()
}

#[rstest]
fn r6105_spawn_casts_spells_with_total_mana_value_ten(
    #[values(2, 3, 4)] seats: usize,
    #[values(0, 1, 2)] bears: usize,
) -> Result<(), ScriptError> {
    let mut library = vec![card("Serra Angel").unwrap()];
    library.extend((0..4).map(|_| bear()));
    library.extend((0..7).map(|_| island()));
    let scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .battlefield(
            0,
            [
                ready(card("Primeval Spawn").unwrap()),
                ready(island()),
                ready(island()),
            ],
        )
        .hand(0, [card("Into the Roil").unwrap()])
        .library(0, library);
    let setup = scenario.clone().setup().unwrap();
    let mut driver = Driver::from_scenario(scenario)?;
    let spawn = driver.target_named("Primeval Spawn")?;
    driver.begin_cast("Into the Roil")?;
    let mut picked = false;
    let mut cast = 0_usize;
    for _ in 0..120 {
        if picked && driver.state().stack().is_empty() {
            break;
        }
        let decision = driver.decision()?.clone();
        match &decision.kind {
            // One spell at a time is picked and cast, among those that fit what is left of the total.
            DecisionKind::ChooseCards(options) => {
                let named = |name: &str| {
                    options
                        .from
                        .iter()
                        .copied()
                        .filter(|id| driver.state().object(*id).unwrap().card().name == name)
                        .collect::<Vec<_>>()
                };
                let (giant, all_bears) = (named("Serra Angel"), named("Grizzly Bears"));
                let left = 4 - cast.saturating_sub(1);
                assert_eq!(
                    (giant.len(), all_bears.len()),
                    (usize::from(cast == 0), left),
                    "the spells that fit"
                );
                assert!(cast < 3, "a third Bears would make 11");
                let pick: Vec<_> = if cast == 0 {
                    giant
                } else {
                    all_bears
                        .into_iter()
                        .take(usize::from(cast <= bears))
                        .collect()
                };
                picked = pick.is_empty() || cast == 2;
                cast += 1;
                driver.answer(Answer::ChooseCards(CardsChoice(pick)))?;
            }
            DecisionKind::ChooseTargets(_) => {
                driver.choose_targets(&[spawn])?;
            }
            DecisionKind::PayMana(_) => {
                driver.answer(Answer::PayMana(PayChoice::Auto))?;
            }
            DecisionKind::YesNo(_) => {
                driver.answer(Answer::YesNo(YesNoChoice(true)))?;
            }
            _ => {
                driver.answer_passively()?;
            }
        }
    }
    assert!(picked, "the pick is asked");
    assert_eq!(r6105_mine(&driver, "Serra Angel"), 1);
    assert_eq!(r6105_mine(&driver, "Grizzly Bears"), bears);
    let exiled = driver.state().zone(Zone::Exile).len();
    assert_eq!(exiled, 10 - 1 - bears, "the rest stay in exile");
    assert!(
        driver.state().zone(Zone::Hand(pid(0))).len() == 1,
        "the Spawn went back to its owner's hand"
    );
    let replayed = replay(&setup, driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), driver.state().state_hash());
    Ok(())
}

/// Passes, answering every question passively, until the stack is empty.
fn r6105_settle(driver: &mut Driver) -> Result<(), ScriptError> {
    for _ in 0..60 {
        if matches!(driver.decision()?.kind, DecisionKind::Priority(_))
            && driver.state().stack().is_empty()
        {
            return Ok(());
        }
        driver.answer_passively()?;
    }
    Err(ScriptError::Stuck("settling".to_owned()))
}

#[rstest]
#[case::cast_with_mana(true)]
#[case::flickered(false)]
fn r6105_spawn_stays_only_when_cast_with_mana(
    #[values(2, 3, 4)] seats: usize,
    #[case] cast: bool,
) -> Result<(), ScriptError> {
    use mtg_testkit::cards::{forest, mountain, plains, swamp};
    let lands = [
        plains(),
        island(),
        swamp(),
        mountain(),
        forest(),
        plains(),
        plains(),
        plains(),
        plains(),
        plains(),
    ];
    let mut board: Vec<_> = lands.into_iter().map(ready).collect();
    if !cast {
        board.push(ready(card("Primeval Spawn").unwrap()));
    }
    let hand = if cast { "Primeval Spawn" } else { "Cloudshift" };
    let scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .library(0, vec![island(); 12])
        .battlefield(0, board)
        .hand(0, [card(hand).unwrap()]);
    let mut driver = Driver::from_scenario(scenario)?;
    if cast {
        driver.cast("Primeval Spawn")?;
    } else {
        let spawn = driver.target_named("Primeval Spawn")?;
        driver.cast_at("Cloudshift", &[spawn])?;
    }
    r6105_settle(&mut driver)?;
    let on_battlefield = r6105_mine(&driver, "Primeval Spawn") == 1;
    assert_eq!(on_battlefield, cast, "a Spawn not cast with mana is exiled");
    let exiled = driver
        .state()
        .zone(Zone::Exile)
        .iter()
        .filter_map(|id| driver.state().object(*id))
        .any(|object| object.card().name == "Primeval Spawn");
    assert_eq!(exiled, !cast);
    Ok(())
}

/// Etali casts the Spawn from the top of a library without paying its mana cost, so it is exiled where it would enter,
/// the attack goes on and the game with it.
#[rstest]
fn r6105_spawn_cast_for_nothing_is_exiled_from_the_stack(
    #[values(2, 4)] seats: usize,
    #[values(0, 1)] owner: usize,
    #[values("Forest", "Urabrask the Hidden", "Torpor Orb")] beside: &str,
) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(seats).at(5, 0, Step::Main1).battlefield(
        0,
        ["Etali, Primal Storm", beside].map(|name| ready(card(name).unwrap())),
    );
    for seat in 0..seats {
        let top = if seat == owner {
            card("Primeval Spawn").unwrap()
        } else {
            island()
        };
        scenario = scenario.library(seat, std::iter::once(top).chain(vec![island(); 6]));
    }
    let setup = scenario.clone().setup().unwrap();
    let mut driver = Driver::from_scenario(scenario)?;
    let mut cast = 0;
    for _ in 0..80 {
        if driver.state().turn().step() == Step::Main2 {
            break;
        }
        match driver.decision()?.kind.clone() {
            DecisionKind::DeclareAttackers(options) => {
                driver.answer(Answer::DeclareAttackers(vec![(
                    options.attackers[0].object,
                    AttackTarget::Player(pid(1)),
                )]))?;
            }
            DecisionKind::ChooseCards(options) => {
                cast += 1;
                driver.answer(Answer::ChooseCards(CardsChoice(vec![options.from[0]])))?;
            }
            DecisionKind::PayMana(_) => {
                driver.answer(Answer::PayMana(PayChoice::Auto))?;
            }
            _ => {
                driver.answer_passively()?;
            }
        }
    }
    assert_eq!(cast, 1, "Etali offers the Spawn");
    assert_eq!(driver.state().turn().step(), Step::Main2);
    assert!(driver.state().stack().is_empty());
    let spawns = |zone: Zone| {
        let ids = driver.state().zone(zone).iter();
        ids.filter(|id| driver.state().object(**id).unwrap().card().name == "Primeval Spawn")
            .count()
    };
    assert_eq!((spawns(Zone::Exile), spawns(Zone::Battlefield)), (1, 0));
    let replayed = replay(&setup, driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), driver.state().state_hash());
    Ok(())
}
