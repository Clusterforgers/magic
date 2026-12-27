//! Goal: drafts a blind reading judged wrong or doubtful play as their Oracle text and rulings say, at two and four seats, with the near misses beside them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_core::mana::ManaType;
use mtg_engine::characteristics::controller_of;
use mtg_engine::choose::{CardsChoice, OptionChoice, Target, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{
    bear, burn, creature, forest, free_creature, healer, island, mountain, plains, swamp, wastes,
};
use mtg_testkit::{Driver, Scenario, ScriptError, attached_to, ready, with_counters};
use rstest::rstest;

use crate::fb27_reported::draft;

/// The definition of the draft `slug` with no fallback to the table: a resolution that fails fails the test.
fn strict(slug: &str) -> Arc<CardDefinition> {
    let mut definition = (*draft(slug)).clone();
    definition.read = false;
    Arc::new(definition)
}

fn pid(seat: usize) -> PlayerId {
    PlayerId::from_index(seat)
}

/// How many cards named `name` are in `zone`.
fn named(driver: &Driver, zone: Zone, name: &str) -> usize {
    driver
        .state()
        .zone(zone)
        .iter()
        .filter(|id| driver.state().object(**id).unwrap().card().name == name)
        .count()
}

fn life(driver: &Driver, seat: usize) -> i32 {
    driver.state().player(pid(seat)).unwrap().life()
}

/// A scenario of `seats` at seat 0's first main phase, with eight Islands in every library and `lands` on seat 0's side.
fn table(seats: usize, lands: &[fn() -> Arc<CardDefinition>]) -> Scenario {
    let mut scenario = Scenario::new(seats).at(1, 0, Step::Main1).battlefield(
        0,
        lands.iter().map(|land| ready(land())).collect::<Vec<_>>(),
    );
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..8).map(|_| island()).collect::<Vec<_>>());
    }
    scenario
}

/// Answers until the stack is empty at a priority or the game ends: the first legal targets (none of an "up to" when
/// `few`), the first cards and options, yes to every question, mana paid automatically.
fn run(driver: &mut Driver, few: bool) -> Result<(), ScriptError> {
    for _ in 0..80 {
        let Ok(decision) = driver.decision().cloned() else {
            return Ok(());
        };
        let at_least = u32::from(!few);
        let answer = match &decision.kind {
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => return Ok(()),
            DecisionKind::ChooseTargets(options) => Answer::ChooseTargets(TargetChoice::Targets(
                options
                    .legal
                    .iter()
                    .copied()
                    .take(options.min.max(at_least) as usize)
                    .collect(),
            )),
            DecisionKind::ChooseCards(options) => Answer::ChooseCards(CardsChoice(
                options
                    .from
                    .iter()
                    .copied()
                    .take(options.min.max(at_least) as usize)
                    .collect(),
            )),
            DecisionKind::ChooseOption(_) => Answer::ChooseOption(OptionChoice(0)),
            DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(true)),
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer)?;
    }
    panic!("the scenario did not settle");
}

#[rstest]
#[case::before_blockers_are_declared(Step::DeclareAttackers, false, 1)]
#[case::the_attacker_is_blocked(Step::DeclareBlockers, true, 0)]
#[case::the_attacker_is_not_blocked(Step::DeclareBlockers, false, 1)]
fn fight_to_the_death_destroys_only_blocked_and_blocking_creatures(
    #[case] when: Step,
    #[case] blocks: bool,
    #[case] left: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[mountain, plains])
            .battlefield(0, [ready(bear())])
            .battlefield(
                1,
                [ready(mtg_testkit::cards::creature("Wall", 1, &[], 0, 4))],
            )
            .hand(0, [strict("fight_to_the_death")]),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    let name = bear().name.clone();
    driver.attack(&[(&name, 1)])?;
    if when == Step::DeclareBlockers {
        while !matches!(driver.decision()?.kind, DecisionKind::DeclareBlockers(_)) {
            driver.pass()?;
        }
        let blocks: &[(&str, &str)] = if blocks { &[("Wall", &name)] } else { &[] };
        driver.block(blocks)?;
    }
    driver.cast("Fight to the Death")?;
    run(&mut driver, false)?;
    assert_eq!(named(&driver, Zone::Battlefield, &name), left);
    assert_eq!(
        named(&driver, Zone::Battlefield, "Wall"),
        usize::from(!blocks)
    );
    Ok(())
}

#[rstest]
#[case::two_seats(2, 6)]
#[case::four_seats(4, 6)]
fn doomsday_excruciator_leaves_six_cards_and_nothing_of_a_smaller_library(
    #[case] seats: usize,
    #[case] left: usize,
) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .battlefield(0, (0..6).map(|_| ready(swamp())))
        .hand(0, [strict("doomsday_excruciator")])
        .library(0, (0..4).map(|_| island()).collect::<Vec<_>>());
    for seat in 1..seats {
        scenario = scenario.library(seat, (0..9).map(|_| island()).collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Doomsday Excruciator")?;
    run(&mut driver, false)?;
    assert_eq!(driver.state().zone(Zone::Library(pid(0))).len(), 4);
    for seat in 1..seats {
        assert_eq!(driver.state().zone(Zone::Library(pid(seat))).len(), left);
    }
    Ok(())
}

#[rstest]
#[case::no_second_target(true, 0)]
#[case::on_a_creature(false, 1)]
fn shatter_the_oath_makes_no_role_without_a_creature_to_wear_it(
    #[case] none: bool,
    #[case] roles: usize,
) -> Result<(), ScriptError> {
    for seats in [2, 4] {
        let mut driver = Driver::from_scenario(
            table(seats, &[swamp, swamp, swamp, swamp, swamp])
                .battlefield(0, [ready(bear())])
                .battlefield(
                    1,
                    [ready(mtg_testkit::cards::creature("Wall", 1, &[], 0, 4))],
                )
                .hand(0, [strict("shatter_the_oath")]),
        )?;
        driver.begin_cast("Shatter the Oath")?;
        driver.choose_targets(&[driver.target_named("Wall")?])?;
        run(&mut driver, none)?;
        assert_eq!(life(&driver, 1), 20);
        let worn = driver
            .state()
            .zone(Zone::Battlefield)
            .iter()
            .filter(|id| {
                driver
                    .state()
                    .object(**id)
                    .unwrap()
                    .card()
                    .name
                    .contains("Wicked")
            })
            .count();
        assert_eq!(worn, roles, "at {seats} seats");
    }
    Ok(())
}

/// A creature card of the name.
fn body(name: &str, power: i32, toughness: i32) -> Arc<CardDefinition> {
    creature(name, 1, &[], power, toughness)
}

/// The cards the player with priority may cast or play now.
fn offered(driver: &Driver) -> Vec<String> {
    let Ok(DecisionKind::Priority(options)) = driver.decision().map(|decision| &decision.kind)
    else {
        return Vec::new();
    };
    options
        .castable
        .iter()
        .chain(&options.playable_lands)
        .map(|id| driver.state().object(*id).unwrap().card().name.clone())
        .collect()
}

#[rstest]
#[case::an_opponent(2, 1)]
#[case::an_opponent_at_four_seats(4, 3)]
fn pain_for_all_hits_a_player_and_never_a_land(
    #[case] seats: usize,
    #[case] seat: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(seats, &[mountain, mountain, mountain])
            .battlefield(0, [ready(body("Host", 3, 3))])
            .battlefield(1, [ready(forest()), ready(body("Wall", 0, 4))])
            .hand(0, [strict("pain_for_all")]),
    )?;
    driver.cast_at("Pain for All", &[driver.target_named("Host")?])?;
    while !matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
        driver.pass()?;
    }
    let DecisionKind::ChooseTargets(options) = &driver.decision()?.kind else {
        unreachable!()
    };
    let wall = driver.target_named("Wall")?;
    assert!(options.legal.contains(&wall));
    // Every player and the Wall: no land, and not the enchanted creature itself.
    assert_eq!(options.legal.len(), seats + 1);
    driver.choose_targets(&[driver.target_player(seat)])?;
    run(&mut driver, false)?;
    assert_eq!(life(&driver, seat), 17);
    Ok(())
}

#[rstest]
#[case::no_wizard(&[], &[], true)]
#[case::an_opponents_wizard_counts(&[], &["Wizard"], false)]
#[case::both_sides(&["Wizard"], &["Wizard"], false)]
fn ixidors_will_counts_every_wizard_on_the_battlefield(
    #[case] mine: &[&str],
    #[case] theirs: &[&str],
    #[case] resolves: bool,
) -> Result<(), ScriptError> {
    let wizard = |_: &&str| {
        let mut card = (*body("Mage", 1, 1)).clone();
        card.subtypes = vec![mtg_core::card::Subtype("Wizard".into())];
        ready(Arc::new(card))
    };
    // Seat 1 casts a Bears with one land left over, seat 0 counters it: {2} for each Wizard cannot be paid.
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(2, 1, Step::Main1)
            .battlefield(0, [ready(island()), ready(island()), ready(island())])
            .battlefield(0, mine.iter().map(wizard).collect::<Vec<_>>())
            .battlefield(1, [ready(forest()), ready(forest()), ready(forest())])
            .battlefield(1, theirs.iter().map(wizard).collect::<Vec<_>>())
            .hand(0, [strict("ixidors_will")])
            .hand(1, [bear()]),
    )?;
    driver.cast("Grizzly Bears")?;
    driver.pass()?;
    driver.begin_cast("Ixidor's Will")?;
    let spell = driver.state().stack()[0];
    let spell = driver.state().object(spell).unwrap().reference();
    driver.choose_targets(&[Target::Object(spell)])?;
    for _ in 0..12 {
        if driver.state().stack().is_empty() {
            break;
        }
        let answer = match &driver.decision()?.kind {
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            // Without a Wizard {0} is asked, which its controller may still refuse (CR 118.5).
            DecisionKind::YesNo(asked) if !asked.only_no => Answer::YesNo(YesNoChoice(true)),
            _ => Driver::passive_answer(&driver.decision()?.clone()),
        };
        driver.answer(answer)?;
    }
    assert_eq!(
        named(&driver, Zone::Battlefield, "Grizzly Bears") == 1,
        resolves
    );
    Ok(())
}

#[rstest]
#[case::two_seats(2)]
#[case::four_seats(4)]
fn preacher_takes_a_creature_of_the_opponent_its_controller_picked(
    #[case] seats: usize,
) -> Result<(), ScriptError> {
    let mut scenario = table(seats, &[]).battlefield(0, [ready(strict("preacher"))]);
    for seat in 1..seats {
        scenario = scenario.battlefield(
            seat,
            [
                ready(body(&format!("First {seat}"), 1, 1)),
                ready(body(&format!("Second {seat}"), 2, 2)),
            ],
        );
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.begin_activation("Preacher")?;
    let picked = seats - 1;
    if seats > 2 {
        assert_eq!(driver.decision()?.player, pid(0));
        driver.answer(Answer::ChooseOption(OptionChoice(picked - 1)))?;
    }
    let decision = driver.decision()?.clone();
    assert_eq!(decision.player, pid(picked));
    let DecisionKind::ChooseTargets(options) = &decision.kind else {
        panic!("{decision:?}")
    };
    assert_eq!(options.legal.len(), 2, "only their own creatures");
    let second = driver.target_named(&format!("Second {picked}"))?;
    driver.choose_targets(&[second])?;
    run(&mut driver, false)?;
    let taken = driver.id_of(&format!("Second {picked}"))?;
    assert_eq!(controller_of(driver.state(), taken), Some(pid(0)));
    Ok(())
}

#[test]
fn preacher_offers_only_opponents_with_a_creature() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(4, &[])
            .battlefield(0, [ready(strict("preacher"))])
            .battlefield(2, [ready(body("Only", 1, 1))]),
    )?;
    driver.begin_activation("Preacher")?;
    run(&mut driver, false)?;
    assert_eq!(
        controller_of(driver.state(), driver.id_of("Only")?),
        Some(pid(0))
    );
    Ok(())
}

#[rstest]
#[case::two_seats(2)]
#[case::four_seats(4)]
fn hankyu_deals_the_aim_counters_it_loses(#[case] seats: usize) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(table(seats, &[]).battlefield(
        0,
        [
            ready(body("Archer", 1, 1)),
            attached_to(
                with_counters(ready(strict("hankyu")), CounterKind::Other("aim".into()), 3),
                0,
                0,
            ),
        ],
    ))?;
    let DecisionKind::Priority(options) = &driver.decision()?.kind else {
        panic!()
    };
    let archer = driver.id_of("Archer")?;
    let granted: Vec<_> = options
        .abilities
        .iter()
        .filter(|ability| ability.object == archer)
        .copied()
        .collect();
    assert_eq!(granted.len(), 2);
    driver.answer(Answer::Priority(PriorityAction::Activate(granted[1])))?;
    driver.choose_targets(&[driver.target_player(1)])?;
    run(&mut driver, false)?;
    assert_eq!(life(&driver, 1), 17);
    let hankyu = driver.id_of("Hankyu")?;
    let left: u32 = driver
        .state()
        .object(hankyu)
        .unwrap()
        .permanent()
        .unwrap()
        .counters()
        .map(|(_, count)| count)
        .sum();
    assert_eq!(left, 0);
    Ok(())
}

#[rstest]
#[case::two_seats(2)]
#[case::four_seats(4)]
fn sanity_grinding_mills_a_card_for_each_blue_symbol_revealed(
    #[case] seats: usize,
) -> Result<(), ScriptError> {
    let blue = || creature("Double Blue", 0, &[Color::Blue, Color::Blue], 1, 1);
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .battlefield(0, [ready(island()), ready(island()), ready(island())])
        .hand(0, [strict("sanity_grinding")])
        .library(
            0,
            vec![blue(), island(), bear(), blue(), island(), island()],
        );
    for seat in 1..seats {
        scenario = scenario.library(seat, (0..9).map(|_| island()).collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast_at("Sanity Grinding", &[driver.target_player(1)])?;
    run(&mut driver, false)?;
    assert_eq!(driver.state().zone(Zone::Graveyard(pid(1))).len(), 4);
    assert_eq!(driver.state().zone(Zone::Library(pid(0))).len(), 6);
    Ok(())
}

/// Seat 1's Hall of Gemstone at seat 0's upkeep, seat 0 naming red: what a Forest and a Wastes make later that turn.
#[rstest]
#[case::a_colored_land(forest(), ManaType::Red)]
#[case::a_colorless_land(wastes(), ManaType::Colorless)]
fn hall_of_gemstone_turns_colored_mana_into_the_chosen_color(
    #[case] land: Arc<CardDefinition>,
    #[case] made: ManaType,
) -> Result<(), ScriptError> {
    let name = land.name.clone();
    let mut driver = Driver::from_scenario(
        table(2, &[])
            .at(3, 0, Step::Untap)
            .battlefield(1, [ready(strict("hall_of_gemstone"))])
            .battlefield(0, [ready(land)]),
    )?;
    while !matches!(driver.decision()?.kind, DecisionKind::ChooseOption(_)) {
        driver.pass()?;
    }
    assert_eq!(driver.decision()?.player, pid(0));
    driver.answer(Answer::ChooseOption(OptionChoice(3)))?;
    driver.pass_until(Step::Main1)?;
    driver.tap_for_mana(&name)?;
    let pool = driver.state().player(pid(0)).unwrap().mana();
    assert_eq!(pool.get(made), 1);
    Ok(())
}

#[test]
fn the_last_agni_kai_keeps_red_mana_between_steps() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[mountain, mountain])
            .battlefield(0, [ready(body("Mine", 5, 5))])
            .battlefield(1, [ready(body("Theirs", 0, 2))])
            .hand(0, [strict("the_last_agni_kai")]),
    )?;
    driver.begin_cast("The Last Agni Kai")?;
    driver.choose_targets(&[driver.target_named("Mine")?])?;
    driver.choose_targets(&[driver.target_named("Theirs")?])?;
    run(&mut driver, false)?;
    let red = |driver: &Driver| {
        driver
            .state()
            .player(pid(0))
            .unwrap()
            .mana()
            .get(ManaType::Red)
    };
    assert_eq!(red(&driver), 3);
    driver.pass_until(Step::BeginCombat)?;
    assert_eq!(red(&driver), 3);
    Ok(())
}

#[rstest]
#[case::two_seats(2)]
#[case::four_seats(4)]
fn knight_rampager_burns_an_opponent_as_it_dies(#[case] seats: usize) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(seats, &[]).battlefield(0, [ready(strict("knight_rampager"))]),
    )?;
    let knight = driver.id_of("Knight Rampager")?;
    driver.manual(ManualAction::Move {
        object: knight,
        to: ManualZone::Graveyard,
    })?;
    run(&mut driver, false)?;
    let lost: Vec<i32> = (0..seats).map(|seat| 20 - life(&driver, seat)).collect();
    assert_eq!(lost[0], 0);
    assert_eq!(lost.iter().sum::<i32>(), 4);
    Ok(())
}

#[rstest]
#[case::two_seats(2)]
#[case::four_seats(4)]
fn explosion_of_riches_burns_once_for_each_card_drawn(
    #[case] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(seats, &[mountain as fn() -> Arc<CardDefinition>; 6])
            .hand(0, [strict("explosion_of_riches")]),
    )?;
    driver.cast("Explosion of Riches")?;
    run(&mut driver, false)?;
    let lost: i32 = (1..seats).map(|seat| 20 - life(&driver, seat)).sum();
    assert_eq!(life(&driver, 0), 20);
    assert_eq!(lost, 5 * i32::try_from(seats).unwrap());
    Ok(())
}

#[rstest]
#[case::druids("oath_of_druids", "Oath of Druids")]
#[case::scholars("oath_of_scholars", "Oath of Scholars")]
#[case::ghouls("oath_of_ghouls", "Oath of Ghouls")]
fn an_oath_targets_an_opponent_the_player_of_the_upkeep_chooses(
    #[case] slug: &str,
    #[case] name: &str,
) -> Result<(), ScriptError> {
    // Seat 2 has the most creatures and cards in hand, and seat 1, whose upkeep it is, the only creature card buried.
    let mut driver = Driver::from_scenario(
        table(4, &[])
            .at(2, 1, Step::Untap)
            .battlefield(0, [ready(strict(slug))])
            .battlefield(2, [ready(bear()), ready(bear())])
            .hand(2, [island(), island(), island()])
            .graveyard(1, [bear()])
            .library(1, (0..5).map(|_| body("Found", 2, 2))),
    )?;
    while !matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
        driver.pass()?;
    }
    let decision = driver.decision()?.clone();
    assert_eq!(decision.player, pid(1), "{name}");
    let DecisionKind::ChooseTargets(options) = &decision.kind else {
        unreachable!()
    };
    let wanted: Vec<Target> = if slug == "oath_of_ghouls" {
        vec![
            driver.target_player(0),
            driver.target_player(2),
            driver.target_player(3),
        ]
    } else {
        vec![driver.target_player(2)]
    };
    assert_eq!(options.legal, wanted);
    run(&mut driver, false)?;
    match slug {
        "oath_of_druids" => assert_eq!(named(&driver, Zone::Battlefield, "Found"), 1),
        "oath_of_scholars" => assert_eq!(driver.state().zone(Zone::Hand(pid(1))).len(), 3),
        _ => assert_eq!(named(&driver, Zone::Hand(pid(1)), "Grizzly Bears"), 1),
    }
    Ok(())
}

#[rstest]
#[case::the_land_uses_it_up(true)]
#[case::the_spell_uses_it_up(false)]
fn serra_paragon_opens_the_graveyard_once_and_exiles_what_it_let_in(
    #[case] land: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[forest, forest])
            .battlefield(0, [ready(strict("serra_paragon"))])
            .graveyard(0, [bear(), wastes()]),
    )?;
    let name = if land { "Wastes" } else { "Grizzly Bears" };
    assert_eq!(offered(&driver).len(), 2);
    if land {
        driver.play_land(name)?;
    } else {
        driver.cast(name)?;
        run(&mut driver, false)?;
    }
    assert!(
        offered(&driver).is_empty(),
        "the permission works once a turn"
    );
    let object = driver.id_of(name)?;
    driver.manual(ManualAction::Move {
        object,
        to: ManualZone::Graveyard,
    })?;
    run(&mut driver, false)?;
    assert_eq!(named(&driver, Zone::Exile, name), 1);
    assert_eq!(life(&driver, 0), 22);
    Ok(())
}

#[test]
fn the_eighth_doctor_exiles_what_it_let_in_as_it_leaves() -> Result<(), ScriptError> {
    let relic = {
        let mut card = (*free_creature("Relic", 1, 1)).clone();
        card.supertypes = [mtg_core::card::Supertype::Legendary].into();
        Arc::new(card)
    };
    let mut driver = Driver::from_scenario(
        table(2, &[])
            .battlefield(0, [ready(strict("the_eighth_doctor"))])
            .graveyard(0, [relic, bear()]),
    )?;
    assert_eq!(offered(&driver), ["Relic"]);
    driver.cast("Relic")?;
    run(&mut driver, false)?;
    let object = driver.id_of("Relic")?;
    driver.manual(ManualAction::Move {
        object,
        to: ManualZone::Graveyard,
    })?;
    run(&mut driver, false)?;
    assert_eq!(named(&driver, Zone::Exile, "Relic"), 1);
    Ok(())
}

#[test]
fn aminatous_augury_casts_one_spell_of_each_type() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .battlefield(0, (0..8).map(|_| ready(island())))
            .hand(0, [strict("aminatous_augury")])
            .library(
                0,
                vec![
                    body("Creature One", 1, 1),
                    body("Creature Two", 1, 1),
                    burn("Bolt One", 3),
                    burn("Bolt Two", 3),
                    wastes(),
                    island(),
                    island(),
                    island(),
                    island(),
                ],
            )
            .library(1, [island()]),
    )?;
    driver.cast("Aminatou's Augury")?;
    run(&mut driver, false)?;
    assert_eq!(offered(&driver).len(), 4);
    driver.cast("Creature One")?;
    run(&mut driver, false)?;
    let mut left = offered(&driver);
    left.sort();
    assert_eq!(left, ["Bolt One", "Bolt Two"]);
    driver.cast_at("Bolt One", &[driver.target_player(1)])?;
    run(&mut driver, false)?;
    assert_eq!(offered(&driver), Vec::<String>::new());
    Ok(())
}

#[rstest]
#[case::with_the_most_permanents(3, false)]
#[case::level(2, true)]
fn damping_engine_stops_the_player_with_the_most_permanents(
    #[case] mine: usize,
    #[case] free: bool,
) -> Result<(), ScriptError> {
    let driver = Driver::from_scenario(
        table(2, &[])
            .battlefield(0, (0..mine).map(|_| ready(island())))
            .battlefield(
                1,
                [
                    ready(mtg_testkit::corpus::card("Damping Engine").unwrap()),
                    ready(island()),
                ],
            )
            .hand(0, [free_creature("Free", 1, 1), wastes(), burn("Shock", 2)]),
    )?;
    let held = offered(&driver);
    assert_eq!(held.contains(&"Free".to_owned()), free);
    assert_eq!(held.contains(&"Wastes".to_owned()), free);
    let DecisionKind::Priority(options) = driver.decision()?.kind.clone() else {
        panic!()
    };
    assert_eq!(options.ignorable.is_empty(), free, "the way out is offered");
    Ok(())
}

#[rstest]
#[case::a_backup_ability(true)]
#[case::another_ability_of_a_creature_with_backup(false)]
fn mirror_shield_hoplite_copies_only_a_backup_ability(
    #[case] backup: bool,
) -> Result<(), ScriptError> {
    let bounder = {
        let mut card = (*free_creature("Backer", 1, 1)).clone();
        let mut rules: Vec<Arc<Ability>> = vec![Arc::new(Ability::Keyword(Keyword::Backup {
            count: 1,
            abilities: Vec::new(),
        }))];
        rules.push(Arc::new(
            serde_json::from_str(
                r#"{"Activated":{"cost":"{0}","targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"charge"}}]}}"#,
            )
            .unwrap(),
        ));
        rules.push(Arc::new(
            serde_json::from_str(
                r#"{"Triggered":{"when":{"LifeGained":{"who":"You"}},"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}}]}}"#,
            )
            .unwrap(),
        ));
        card.rules = rules;
        Arc::new(card)
    };
    let mut scenario = table(2, &[plains, plains, plains])
        .battlefield(0, [ready(strict("mirror_shield_hoplite"))]);
    scenario = if backup {
        scenario.hand(0, [bounder])
    } else {
        scenario
            .battlefield(0, [ready(bounder)])
            .battlefield(0, [ready(healer("Mender", 0))])
    };
    let mut driver = Driver::from_scenario(scenario)?;
    if backup {
        driver.cast("Backer")?;
    } else {
        driver.begin_activation("Mender")?;
    }
    run(&mut driver, false)?;
    let counters: u32 = driver
        .state()
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| driver.state().object(*id).unwrap().permanent())
        .flat_map(|permanent| {
            permanent
                .counters()
                .map(|(_, count)| count)
                .collect::<Vec<_>>()
        })
        .sum();
    assert_eq!(counters, if backup { 2 } else { 1 });
    Ok(())
}

#[rstest]
#[case::fewer_than_mine(2, 0)]
#[case::as_many(3, 0)]
#[case::more_than_mine(4, 1)]
fn dora_milaje_elite_counts_the_lands_of_one_opponent(
    #[case] theirs: usize,
    #[case] tokens: usize,
) -> Result<(), ScriptError> {
    let mut scenario = table(4, &[plains, plains, plains]).hand_named(0, ["Dora Milaje Elite"]);
    for seat in 1..4 {
        let lands = if seat == 2 { theirs } else { 1 };
        scenario = scenario.battlefield(seat, (0..lands).map(|_| ready(island())));
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Dora Milaje Elite")?;
    run(&mut driver, false)?;
    assert_eq!(named(&driver, Zone::Battlefield, "Vibranium"), tokens);
    Ok(())
}
