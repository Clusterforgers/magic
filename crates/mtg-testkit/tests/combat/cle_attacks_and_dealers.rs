//! Goal: who may be attacked and who dealt combat damage: The Aetherspark can't be attacked while attached to a creature
//! (CR 508.1b) and stays attacked when it becomes attached afterwards, Island Sanctuary closes its controller to creatures
//! without flying or islandwalk until their next turn (those that arrive later too, the enchantment gone too) and to no
//! planeswalker, and Admiral Beckett Brass, Blitzball, Estinien Varlineau, Inferno Trap and Lost Monarch of Ifnir count each source that dealt combat damage
//! to a player this turn once, as it was then, also when it has left.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::card::Supertype;
use mtg_engine::choose::{Target, YesNoChoice};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::turn::Step;
use mtg_engine::{PresetPermanent, zones::Zone};
use mtg_testkit::cards::{forest, free_creature, walker};
use mtg_testkit::scenario::{attached_to, with_counters};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_all, cle_card, cle_controller, cle_settle, cle_until};
use crate::common::pid;

const SPARK: &str = "The Aetherspark";

/// A free creature with the subtype and the keywords given as rules JSON.
fn with(name: &str, subtype: &str, keywords: &[&str]) -> Arc<CardDefinition> {
    let mut card = free_creature(name, 1, 1)
        .as_ref()
        .clone()
        .with_subtype(subtype);
    for keyword in keywords {
        let ability: Ability =
            serde_json::from_str(&format!(r#"{{"Keyword":{keyword}}}"#)).unwrap();
        card = card.with_rules(ability);
    }
    Arc::new(card)
}

/// The defenders the creature called `name` may attack; empty when it is not offered.
fn open(driver: &Driver, name: &str) -> Vec<AttackTarget> {
    let DecisionKind::DeclareAttackers(options) = &driver.decision().unwrap().kind else {
        return Vec::new();
    };
    options
        .attackers
        .iter()
        .find(|option| driver.state().object(option.object).unwrap().card().name == name)
        .map_or_default(|option| option.defenders.clone())
}

#[rstest]
#[case::attached(true)]
#[case::loose(false)]
fn cle_an_attached_aetherspark_cant_be_attacked(
    #[values(2, 4)] seats: usize,
    #[case] attached: bool,
) -> Result<(), ScriptError> {
    let mut spark = with_counters(ready(cle_card("the_aetherspark")), CounterKind::Loyalty, 4);
    if attached {
        spark = attached_to(spark, 1, 0);
    }
    let scenario = Scenario::new(seats)
        .at(2, 0, Step::DeclareAttackers)
        .battlefield(0, [ready(free_creature("A", 1, 1))])
        .battlefield(
            1,
            [
                ready(free_creature("Bearer", 1, 1)),
                spark,
                ready(walker("Chandra", 3)),
            ],
        );
    let mut driver = Driver::from_scenario(scenario)?;
    let found = open(&driver, "A");
    let spark = AttackTarget::Planeswalker(driver.id_of(SPARK)?);
    let chandra = AttackTarget::Planeswalker(driver.id_of("Chandra")?);
    assert_eq!(found.contains(&spark), !attached);
    assert!(found.contains(&chandra) && found.contains(&AttackTarget::Player(pid(1))));
    if !attached {
        // It becomes attached during the attack: it goes on being attacked.
        let a = driver.id_of("A")?;
        driver.answer(Answer::DeclareAttackers(vec![(a, spark)]))?;
        assert_eq!(driver.state().combat().attackers()[0].target(), spark);
    }
    Ok(())
}

/// Seat 1 enchanted by its Island Sanctuary at its draw step, which it uses or not; then seat 0 (or the seat before it)
/// attacks with creatures of every kind.
#[rstest]
fn cle_an_island_sanctuary_lets_only_flyers_and_islandwalkers_through(
    #[values(2, 3, 4)] seats: usize,
    #[values(false, true)] skipped: bool,
    #[values(false, true)] gone: bool,
) -> Result<(), ScriptError> {
    let island_walk = r#"{"Landwalk":[{"Subtype":"Island"}]}"#;
    let swamp_walk = r#"{"Landwalk":[{"Subtype":"Swamp"}]}"#;
    let attackers = [
        with("Walker", "Bear", &[]),
        with("Flyer", "Bird", &[r#""Flying""#]),
        with("Merfolk", "Merfolk", &[island_walk]),
        with("Wraith", "Wraith", &[swamp_walk]),
    ];
    let mut scenario = Scenario::new(seats)
        .at(2, 0, Step::Upkeep)
        .battlefield(
            0,
            [
                ready(cle_card("island_sanctuary")),
                ready(walker("Chandra", 3)),
            ],
        )
        .battlefield(1, attackers.into_iter().map(ready))
        .hand(1, vec![free_creature("Late", 1, 1)]);
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
    }
    let mut driver = Driver::from_scenario(scenario)?;
    cle_until(&mut driver, |kind| matches!(kind, DecisionKind::YesNo(_)))?;
    let before = driver.state().zone(Zone::Hand(pid(0))).len();
    driver.answer(Answer::YesNo(YesNoChoice(skipped)))?;
    let after = driver.state().zone(Zone::Hand(pid(0))).len();
    assert_eq!(after - before, usize::from(!skipped));
    if gone {
        let sanctuary = driver.id_of("Island Sanctuary")?;
        driver.manual(ManualAction::Move {
            object: sanctuary,
            to: ManualZone::Graveyard,
        })?;
    }
    driver.idle_until(3, Step::DeclareAttackers)?;
    let me = AttackTarget::Player(pid(0));
    let chandra = AttackTarget::Planeswalker(driver.id_of("Chandra")?);
    for (name, passes) in [
        ("Walker", false),
        ("Flyer", true),
        ("Merfolk", true),
        ("Wraith", false),
    ] {
        let found = open(&driver, name);
        assert_eq!(found.contains(&me), passes || !skipped, "{name}");
        assert!(
            found.contains(&chandra),
            "{name} may attack the planeswalker"
        );
    }
    Ok(())
}

fn pirate(name: &str, keywords: &[&str]) -> Arc<CardDefinition> {
    with(name, "Pirate", keywords)
}

/// Seat 0 with Admiral Beckett Brass and `crew` at its declare attackers step; every other seat has a permanent of its own.
fn admiral(seats: usize, crew: Vec<Arc<CardDefinition>>) -> Driver {
    let mut ours: Vec<PresetPermanent> = vec![ready(cle_card("admiral_beckett_brass"))];
    ours.extend(crew.into_iter().map(ready));
    let mut scenario = Scenario::new(seats)
        .at(5, 0, Step::DeclareAttackers)
        .battlefield(0, ours);
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
        if seat > 0 {
            let loot = free_creature(&format!("Loot {seat}"), 1, 9);
            scenario = scenario.battlefield(seat, [ready(loot)]);
        }
    }
    Driver::from_scenario(scenario).unwrap()
}

/// Every seat's Loot the end step's trigger may target.
fn loot(driver: &mut Driver) -> Result<Vec<usize>, ScriptError> {
    let turn = driver.state().turn().number();
    cle_until(driver, |kind| {
        matches!(
            kind,
            DecisionKind::ChooseTargets(_) | DecisionKind::DeclareAttackers(_)
        )
    })?;
    let DecisionKind::ChooseTargets(options) = &driver.decision()?.kind else {
        assert!(
            driver.state().turn().number() > turn,
            "the end step went by"
        );
        return Ok(Vec::new());
    };
    let mut seats: Vec<usize> = options
        .legal
        .iter()
        .filter_map(|target| match target {
            Target::Object(object) => driver.state().object(object.id),
            Target::Player(_) => None,
        })
        .map(|object| usize::try_from(object.controller().0).unwrap())
        .collect();
    seats.sort_unstable();
    seats.dedup();
    Ok(seats)
}

#[rstest]
#[case::three_at_one(4, &[("One", 1), ("Two", 1), ("Three", 1)], &[1])]
#[case::two_at_one(4, &[("One", 1), ("Two", 1), ("Three", 2)], &[])]
#[case::nobody(3, &[], &[])]
#[case::a_double_striker_is_one(3, &[("Two", 1), ("Twice", 1)], &[])]
#[case::a_bear_is_no_pirate(3, &[("One", 1), ("Two", 1), ("Bear", 1)], &[])]
#[case::two_players(4, &[("One", 1), ("Two", 1), ("Three", 1), ("Admiral Beckett Brass", 2), ("Twice", 2), ("Four", 2)], &[1, 2])]
fn cle_beckett_takes_from_a_player_three_pirates_hit(
    #[case] seats: usize,
    #[case] attack: &[(&str, usize)],
    #[case] open: &[usize],
    #[values(false, true)] sunk: bool,
) -> Result<(), ScriptError> {
    let mut driver = admiral(
        seats,
        vec![
            pirate("One", &[]),
            pirate("Two", &[]),
            pirate("Three", &[]),
            pirate("Four", &[]),
            pirate("Twice", &[r#""DoubleStrike""#]),
            with("Bear", "Bear", &[]),
        ],
    );
    driver.attack(attack)?;
    if !attack.is_empty() {
        driver.idle_until(5, Step::Main2)?;
    }
    if sunk {
        // The pirates that dealt the damage have left since.
        for name in ["One", "Two"] {
            let object = driver.id_of(name)?;
            driver.manual(ManualAction::Move {
                object,
                to: ManualZone::Graveyard,
            })?;
        }
    }
    assert_eq!(loot(&mut driver)?, open);
    if let Some(first) = open.first() {
        let name = format!("Loot {first}");
        let target = driver.target_named(&name)?;
        driver.choose_targets(&[target])?;
        cle_settle(&mut driver)?;
        let id = cle_all(&driver, &name)[0];
        assert_eq!(cle_controller(&driver, id), 0);
    }
    Ok(())
}

#[rstest]
#[case::a_legend(true, true)]
#[case::no_legend(false, false)]
fn cle_blitzball_scores_for_a_legend_that_hit_even_once_it_left(
    #[case] legendary: bool,
    #[case] scores: bool,
) -> Result<(), ScriptError> {
    let mut star = free_creature("Star", 1, 1).as_ref().clone();
    if legendary {
        star = star.with_supertype(Supertype::Legendary);
    }
    let mut scenario = Scenario::new(3)
        .at(5, 0, Step::DeclareAttackers)
        .battlefield(0, [ready(cle_card("blitzball")), ready(Arc::new(star))]);
    for seat in 0..3 {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.attack(&[("Star", 2)])?;
    driver.pass_until(Step::Main2)?;
    let object = driver.id_of("Star")?;
    driver.manual(ManualAction::Move {
        object,
        to: ManualZone::Hand,
    })?;
    assert_eq!(driver.offered_abilities("Blitzball")?.contains(&1), scores);
    Ok(())
}

#[rstest]
#[case::zombie("Zombie", 3)]
#[case::human("Human", 0)]
fn cle_the_monarch_mills_after_a_zombie_that_left(
    #[case] kind: &str,
    #[case] milled: usize,
) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(3)
        .at(5, 0, Step::DeclareAttackers)
        .battlefield(
            0,
            [
                ready(cle_card("lost_monarch_of_ifnir")),
                ready(with("Hitter", kind, &[])),
            ],
        );
    for seat in 0..3 {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.attack(&[("Hitter", 1)])?;
    driver.pass_until(Step::EndCombat)?;
    let object = driver.id_of("Hitter")?;
    driver.manual(ManualAction::Move {
        object,
        to: ManualZone::Exile,
    })?;
    driver.pass_until(Step::Main2)?;
    cle_settle(&mut driver)?;
    let forests = driver.state().zone(Zone::Graveyard(pid(0))).len();
    assert_eq!(forests, milled);
    Ok(())
}

#[rstest]
#[case::two_creatures(&[("One", 1), ("Two", 1)], true)]
#[case::one_twice(&[("Twice", 1)], false)]
#[case::at_two_players(&[("One", 1), ("Two", 2)], false)]
#[case::no_attack(&[], false)]
fn cle_inferno_trap_costs_one_red_for_two_creatures_that_hit(
    #[case] attack: &[(&str, usize)],
    #[case] cheap: bool,
    #[values(false, true)] sunk: bool,
) -> Result<(), ScriptError> {
    let crew = [
        ready(free_creature("One", 1, 1)),
        ready(free_creature("Two", 1, 1)),
        ready(with("Twice", "Bear", &[r#""DoubleStrike""#])),
    ];
    let mut scenario = Scenario::new(4)
        .at(5, 0, Step::DeclareAttackers)
        .battlefield(0, crew)
        .hand(1, [cle_card("inferno_trap")])
        .battlefield(1, [ready(mtg_testkit::cards::mountain())]);
    for seat in 0..4 {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.attack(attack)?;
    driver.idle_until(5, Step::Main2)?;
    if sunk {
        for name in ["One", "Two"] {
            let object = driver.id_of(name)?;
            driver.manual(ManualAction::Move {
                object,
                to: ManualZone::Hand,
            })?;
        }
    }
    driver.pass()?;
    let decision = driver.decision()?;
    assert_eq!(decision.player, pid(1));
    let DecisionKind::Priority(options) = &decision.kind else {
        panic!("seat 1 has priority");
    };
    assert_eq!(!options.castable.is_empty(), cheap);
    Ok(())
}

/// The counters follow the combat damage of the equipped creature, on its controller's turn and while it is attached.
#[rstest]
#[case::attached(true, 3, 7)]
#[case::attached_without_power(true, 0, 4)]
#[case::loose(false, 3, 4)]
fn cle_the_aetherspark_counts_the_damage_of_the_equipped_creature(
    #[case] attached: bool,
    #[case] power: i32,
    #[case] loyalty: u32,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut spark = with_counters(ready(cle_card("the_aetherspark")), CounterKind::Loyalty, 4);
    if attached {
        spark = attached_to(spark, 0, 0);
    }
    let scenario = Scenario::new(seats)
        .at(5, 0, Step::DeclareAttackers)
        .battlefield(0, [ready(free_creature("Bearer", power, 1)), spark]);
    let mut driver = Driver::from_scenario(scenario)?;
    driver.attack(&[("Bearer", 1)])?;
    driver.idle_until(5, Step::Main2)?;
    let spark = driver.id_of(SPARK)?;
    let held = driver.state().object(spark).unwrap();
    assert_eq!(
        held.permanent().unwrap().counters_of(&CounterKind::Loyalty),
        loyalty
    );
    Ok(())
}

/// Estinien draws for each opponent it or a Dragon dealt combat damage, a Dragon that has left since with the others.
#[rstest]
#[case::nobody(4, &[], 0)]
#[case::itself(2, &[("Estinien Varlineau", 1)], 1)]
#[case::two_hit_one_player(4, &[("Drake", 1), ("Estinien Varlineau", 1)], 1)]
#[case::two_players(4, &[("Drake", 1), ("Estinien Varlineau", 3)], 2)]
#[case::no_dragon(4, &[("Bear", 1), ("Drake", 2)], 1)]
fn cle_estinien_counts_the_opponents_it_or_a_dragon_hit(
    #[case] seats: usize,
    #[case] attack: &[(&str, usize)],
    #[case] hit: i32,
    #[values(false, true)] slain: bool,
) -> Result<(), ScriptError> {
    let crew = [
        cle_card("estinien_varlineau"),
        with("Drake", "Dragon", &[]),
        with("Bear", "Bear", &[]),
    ];
    let mut scenario = Scenario::new(seats)
        .at(5, 0, Step::DeclareAttackers)
        .battlefield(0, crew.map(ready));
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.attack(attack)?;
    if !attack.is_empty() {
        driver.idle_until(5, Step::EndCombat)?;
    }
    if slain {
        let object = driver.id_of("Drake")?;
        driver.manual(ManualAction::Move {
            object,
            to: ManualZone::Graveyard,
        })?;
    }
    driver.idle_until(5, Step::End)?;
    let seat = driver.state().player(pid(0)).unwrap();
    assert_eq!(seat.life(), 20 - hit);
    let drawn = i32::try_from(driver.state().zone(Zone::Hand(pid(0))).len()).unwrap();
    assert_eq!(drawn, hit);
    Ok(())
}
