//! Goal: restrictions of resolved spells keep their group open while "those creatures" stays closed, and the drafts read against their Oracle text play the clauses they left out.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::{CardType, Subtype};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;
use mtg_engine::choose::{
    CardsChoice, ModeChoice, NumberChoice, OptionChoice, Target, TargetChoice, YesNoChoice,
};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{burn, creature, forest, free_creature, island, mountain, plains, wastes};
use mtg_testkit::{Driver, Scenario, ScriptError, attached_to, ready, tapped};
use rstest::rstest;

use crate::fb27_reported::draft;

/// The definition of the card `slug`, free to cast and with no fallback to the table.
fn free(slug: &str) -> Arc<CardDefinition> {
    let mut definition = (*draft(slug)).clone();
    definition.read = false;
    definition.mana_cost = Some(ManaCost::default());
    Arc::new(definition)
}

fn pid(seat: usize) -> PlayerId {
    PlayerId::from_index(seat)
}

fn named(driver: &Driver, zone: Zone, name: &str) -> usize {
    driver
        .state()
        .zone(zone)
        .iter()
        .filter(|id| driver.state().object(**id).unwrap().card().name == name)
        .count()
}

fn is_tapped(driver: &Driver, name: &str) -> bool {
    let id = driver.id_of(name).unwrap();
    driver
        .state()
        .object(id)
        .unwrap()
        .permanent()
        .unwrap()
        .tapped()
}

fn life(driver: &Driver, seat: usize) -> i32 {
    driver.state().player(pid(seat)).unwrap().life()
}

fn hand(driver: &Driver, seat: usize) -> usize {
    driver.state().zone(Zone::Hand(pid(seat))).len()
}

/// Seat 0's first main phase with cards in every library and eight lands of every sort seat 0 needs.
fn table(seats: usize) -> Scenario {
    let mut scenario = Scenario::new(seats).at(1, 0, Step::Main1);
    for land in [plains, mountain, forest, wastes] {
        scenario = scenario.battlefield(0, (0..3).map(|_| ready(land())).collect::<Vec<_>>());
    }
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..12).map(|_| island()).collect::<Vec<_>>());
    }
    scenario
}

/// The answer that goes on: the most targets, cards and modes offered, yes, mana paid automatically.
fn eager(driver: &Driver) -> Answer {
    let decision = driver.decision().unwrap();
    match &decision.kind {
        DecisionKind::ChooseTargets(options) => Answer::ChooseTargets(TargetChoice::Targets(
            options
                .legal
                .iter()
                .copied()
                .take(options.max.max(1) as usize)
                .collect(),
        )),
        DecisionKind::ChooseCards(options) => Answer::ChooseCards(CardsChoice(
            options
                .from
                .iter()
                .copied()
                .take(options.max.max(1) as usize)
                .collect(),
        )),
        DecisionKind::ChooseMode(options) => Answer::ChooseMode(ModeChoice::Modes(
            options
                .modes
                .iter()
                .take(options.max as usize)
                .map(|mode| mode.index)
                .collect(),
        )),
        DecisionKind::ChooseNumber(options) => {
            Answer::ChooseNumber(NumberChoice::Number(options.max.unwrap_or(2).min(2)))
        }
        DecisionKind::ChooseOption(_) => Answer::ChooseOption(OptionChoice(0)),
        DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(true)),
        DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
        _ => Driver::passive_answer(decision),
    }
}

/// Goes on until the stack is empty at a priority.
fn run(driver: &mut Driver) -> Result<(), ScriptError> {
    for _ in 0..80 {
        match driver.decision().map(|decision| &decision.kind) {
            Err(_) => return Ok(()),
            Ok(DecisionKind::Priority(_)) if driver.state().stack().is_empty() => return Ok(()),
            Ok(_) => {}
        }
        let answer = eager(driver);
        driver.answer(answer)?;
    }
    panic!("the scenario did not settle: {:?}", driver.decision());
}

/// Puts the card in `seat`'s hand onto the battlefield, as a flash or a token would arrive.
fn arrive(driver: &mut Driver, seat: usize, name: &str) -> Result<ObjectId, ScriptError> {
    let object = anywhere(driver, name);
    driver.manual_by(
        pid(seat),
        &ManualAction::Move {
            object,
            to: ManualZone::Battlefield,
        },
    )?;
    driver.id_of(name)
}

/// The first object of the name in any zone.
fn anywhere(driver: &Driver, name: &str) -> ObjectId {
    let state = driver.state();
    (0..state.players().len())
        .flat_map(|seat| [Zone::Hand(pid(seat)), Zone::Graveyard(pid(seat))])
        .chain([Zone::Battlefield, Zone::Exile])
        .flat_map(|zone| state.zone(zone).iter().copied())
        .find(|id| state.object(*id).unwrap().card().name == name)
        .unwrap()
}

/// Seat 0 casts the card, aimed at seat 1 when it aims, and it resolves.
fn cast(driver: &mut Driver, name: &str) -> Result<(), ScriptError> {
    driver.begin_cast(name)?;
    if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
        driver.choose_targets(&[driver.target_player(1)])?;
    }
    run(driver)
}

#[rstest]
#[case::falter("falter", "Falter", false)]
#[case::magmatic_chasm("magmatic_chasm", "Magmatic Chasm", false)]
#[case::seismic_stomp("seismic_stomp", "Seismic Stomp", false)]
#[case::those_creatures_are_closed("taunt_from_the_rampart", "Taunt from the Rampart", true)]
fn a_creature_that_arrives_later_is_in_the_group_only_while_it_is_open(
    #[case] slug: &str,
    #[case] name: &str,
    #[case] blocks: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(free_creature("Attacker", 2, 2))])
            .battlefield(1, [ready(free_creature("Early", 0, 4))])
            .hand(0, [free(slug)])
            .hand(1, [free_creature("Late", 0, 4)]),
    )?;
    cast(&mut driver, name)?;
    arrive(&mut driver, 1, "Late")?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Attacker", 1)])?;
    let mut able = Vec::new();
    while driver.state().turn().step() != Step::EndCombat {
        if let DecisionKind::DeclareBlockers(options) = &driver.decision()?.kind {
            able = options
                .blockers
                .iter()
                .filter(|blocker| !blocker.can_block.is_empty())
                .map(|blocker| {
                    driver
                        .state()
                        .object(blocker.object)
                        .unwrap()
                        .card()
                        .name
                        .clone()
                })
                .collect();
        }
        driver.answer_passively()?;
    }
    let expected: &[&str] = if blocks { &["Late"] } else { &[] };
    assert_eq!(able, expected);
    Ok(())
}

#[rstest]
#[case::exhaustion("exhaustion", "Exhaustion", true)]
#[case::mana_vapors("mana_vapors", "Mana Vapors", true)]
#[case::those_creatures_are_closed("sleep", "Sleep", false)]
fn a_permanent_that_arrives_later_stays_tapped_only_while_the_group_is_open(
    #[case] slug: &str,
    #[case] name: &str,
    #[case] held: bool,
) -> Result<(), ScriptError> {
    let late = || {
        if slug == "mana_vapors" {
            island()
        } else {
            free_creature("Island", 1, 1)
        }
    };
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .library(0, (0..9).map(|_| forest()).collect::<Vec<_>>())
            .library(1, (0..9).map(|_| forest()).collect::<Vec<_>>())
            .hand(0, [free(slug)])
            .hand(1, [late()]),
    )?;
    cast(&mut driver, name)?;
    let object = arrive(&mut driver, 1, "Island")?;
    driver.manual_by(pid(1), &ManualAction::Tap { object })?;
    driver.idle_until(2, Step::Upkeep)?;
    assert_eq!(is_tapped(&driver, "Island"), held);
    // The effect waits for one untap step only.
    driver.idle_until(4, Step::Upkeep)?;
    assert!(!is_tapped(&driver, "Island"));
    Ok(())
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
#[case::release_to_the_wind("release_to_the_wind", "Release to the Wind", false)]
#[case::aerial_extortionist("aerial_extortionist", "Aerial Extortionist", false)]
#[case::rooting_moloch("rooting_moloch", "Rooting Moloch", true)]
fn an_exiled_card_can_be_cast_from_exile(
    #[case] slug: &str,
    #[case] name: &str,
    #[case] buried: bool,
) -> Result<(), ScriptError> {
    let relic = if buried {
        draft("ash_barrens")
    } else {
        Arc::new(
            CardDefinition::new("Relic")
                .with_type(CardType::Artifact)
                .with_mana_cost(ManaCost::default()),
        )
    };
    let held = relic.name.clone();
    let mut scenario = table(2).hand(0, [free(slug)]);
    scenario = if buried {
        scenario.graveyard(0, [relic])
    } else {
        scenario.battlefield(0, [ready(relic)])
    };
    let mut driver = Driver::from_scenario(scenario)?;
    driver.begin_cast(name)?;
    for _ in 0..40 {
        if matches!(driver.decision()?.kind, DecisionKind::Priority(_))
            && driver.state().stack().is_empty()
        {
            break;
        }
        let answer = if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
            Answer::ChooseTargets(TargetChoice::Targets(vec![Target::Object(
                driver
                    .state()
                    .object(anywhere(&driver, &held))
                    .unwrap()
                    .reference(),
            )]))
        } else {
            eager(&driver)
        };
        driver.answer(answer)?;
    }
    assert_eq!(named(&driver, Zone::Exile, &held), 1);
    assert!(offered(&driver).contains(&held));
    Ok(())
}

#[rstest]
#[case::none(0)]
#[case::one(1)]
#[case::three(3)]
fn plumb_the_forbidden_is_copied_for_each_creature_sacrificed(
    #[case] sacrificed: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                (0..sacrificed)
                    .map(|_| ready(free_creature("Fodder", 1, 1)))
                    .collect::<Vec<_>>(),
            )
            .hand(0, [free("plumb_the_forbidden")]),
    )?;
    driver.begin_cast("Plumb the Forbidden")?;
    for _ in 0..80 {
        let decision = driver.decision()?;
        let answer = match &decision.kind {
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => break,
            DecisionKind::ChooseNumber(options) => {
                Answer::ChooseNumber(NumberChoice::Number(options.max.unwrap_or(0)))
            }
            // Without a creature the cost is shown, and cannot be chosen.
            DecisionKind::ChooseCosts(options) => {
                assert_eq!((sacrificed, options.optional.len()), (0, 0));
                assert_eq!(options.barred.len(), 1);
                Answer::ChooseCosts(options.least())
            }
            _ => eager(&driver),
        };
        driver.answer(answer)?;
    }
    assert_eq!(named(&driver, Zone::Battlefield, "Fodder"), 0);
    assert_eq!(hand(&driver, 0), sacrificed + 1);
    assert_eq!(life(&driver, 0), 19 - i32::try_from(sacrificed).unwrap());
    Ok(())
}

#[rstest]
#[case::no_creature_left(0, 22)]
#[case::two_creatures(2, 22)]
fn feast_of_the_victorious_dead_gains_life_and_places_counters_without_targets(
    #[case] mine: usize,
    #[case] total: i32,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(free("feast_of_the_victorious_dead"))])
            .battlefield(
                0,
                (0..mine)
                    .map(|_| ready(free_creature("Mourner", 1, 1)))
                    .collect::<Vec<_>>(),
            )
            .battlefield(
                1,
                (0..2)
                    .map(|_| ready(free_creature("Doomed", 1, 1)))
                    .collect::<Vec<_>>(),
            ),
    )?;
    for _ in 0..2 {
        let object = driver.id_of("Doomed")?;
        driver.manual_by(
            pid(1),
            &ManualAction::Move {
                object,
                to: ManualZone::Graveyard,
            },
        )?;
    }
    driver.idle_until(1, Step::End)?;
    run(&mut driver)?;
    assert_eq!(life(&driver, 0), total);
    let counters: u32 = driver
        .state()
        .zone(Zone::Battlefield)
        .iter()
        .map(|id| driver.state().object(*id).unwrap())
        .filter(|object| object.card().name == "Mourner")
        .map(|object| {
            object
                .permanent()
                .unwrap()
                .counters_of(&mtg_cards::value::CounterKind::PlusOnePlusOne)
        })
        .sum();
    assert_eq!(counters, if mine == 0 { 0 } else { 2 });
    Ok(())
}

#[test]
fn hofri_ghostforge_returns_the_card_when_the_token_leaves() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(free("hofri_ghostforge"))])
            .battlefield(0, [ready(free_creature("Hero", 3, 3))]),
    )?;
    let object = driver.id_of("Hero")?;
    driver.manual(ManualAction::Move {
        object,
        to: ManualZone::Graveyard,
    })?;
    run(&mut driver)?;
    assert_eq!(named(&driver, Zone::Exile, "Hero"), 1);
    assert_eq!(named(&driver, Zone::Battlefield, "Hero"), 1);
    let object = *driver
        .state()
        .zone(Zone::Battlefield)
        .iter()
        .find(|id| driver.state().object(**id).unwrap().card().name == "Hero")
        .unwrap();
    driver.manual(ManualAction::Move {
        object,
        to: ManualZone::Graveyard,
    })?;
    run(&mut driver)?;
    assert_eq!(named(&driver, Zone::Exile, "Hero"), 0);
    assert_eq!(named(&driver, Zone::Graveyard(pid(0)), "Hero"), 1);
    Ok(())
}

#[test]
fn tranquil_frillback_pays_as_it_resolves_and_picks_that_many_modes() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .graveyard(1, [forest(), forest()])
            .battlefield(
                1,
                [ready(Arc::new(
                    CardDefinition::new("Relic").with_type(CardType::Artifact),
                ))],
            )
            .hand(0, [free("tranquil_frillback")]),
    )?;
    driver.begin_cast("Tranquil Frillback")?;
    for _ in 0..40 {
        let decision = driver.decision()?;
        let answer = match &decision.kind {
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => break,
            // Two payments of {G}: the last two modes, aimed at the opponent.
            DecisionKind::ChooseMode(options) => {
                assert_eq!(options.max, 2);
                Answer::ChooseMode(ModeChoice::Modes(vec![1, 2]))
            }
            DecisionKind::ChooseTargets(_) => {
                Answer::ChooseTargets(TargetChoice::Targets(vec![driver.target_player(1)]))
            }
            _ => eager(&driver),
        };
        driver.answer(answer)?;
    }
    assert_eq!(life(&driver, 0), 24);
    assert_eq!(driver.state().zone(Zone::Graveyard(pid(1))), []);
    assert_eq!(named(&driver, Zone::Battlefield, "Relic"), 1);
    Ok(())
}

#[test]
fn bosium_strip_exiles_the_spell_it_let_you_cast() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(free("bosium_strip"))])
            .graveyard(0, [burn("Shock", 2)]),
    )?;
    driver.begin_activation("Bösium Strip")?;
    run(&mut driver)?;
    cast(&mut driver, "Shock")?;
    assert_eq!(life(&driver, 1), 18);
    assert_eq!(named(&driver, Zone::Exile, "Shock"), 1);
    Ok(())
}

#[rstest]
#[case::myr_incubator("myr_incubator", "Myr Incubator")]
#[case::crown_of_the_ages("crown_of_the_ages", "Crown of the Ages")]
fn an_activation_that_prints_a_tap_needs_an_untapped_source(
    #[case] slug: &str,
    #[case] name: &str,
) -> Result<(), ScriptError> {
    let mut aura = CardDefinition::new("Rag").with_type(CardType::Enchantment);
    aura.subtypes = vec![Subtype("Aura".into())];
    for (source, able) in [(ready(free(slug)), true), (tapped(free(slug)), false)] {
        let driver = Driver::from_scenario(
            table(2)
                .battlefield(
                    0,
                    [
                        ready(free_creature("Host", 1, 1)),
                        ready(free_creature("Other", 1, 1)),
                    ],
                )
                .battlefield(
                    0,
                    [source, attached_to(ready(Arc::new(aura.clone())), 0, 12)],
                ),
        )?;
        assert_eq!(!driver.offered_abilities(name)?.is_empty(), able, "{name}");
    }
    Ok(())
}

#[test]
fn tragic_arrogance_lets_one_permanent_stand_for_two_types() -> Result<(), ScriptError> {
    let golem = CardDefinition::new("Golem")
        .with_type(CardType::Artifact)
        .with_type(CardType::Creature)
        .with_power_toughness(2, 2);
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                1,
                [
                    ready(Arc::new(golem)),
                    ready(creature("Spare", 1, &[], 2, 2)),
                ],
            )
            .hand(0, [free("tragic_arrogance")]),
    )?;
    cast(&mut driver, "Tragic Arrogance")?;
    assert_eq!(named(&driver, Zone::Battlefield, "Golem"), 1);
    assert_eq!(named(&driver, Zone::Battlefield, "Spare"), 0);
    Ok(())
}

#[test]
fn plague_reaver_comes_back_under_the_chosen_opponent() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(free("plague_reaver"))])
            .hand(0, [forest(), forest()]),
    )?;
    driver.begin_activation("Plague Reaver")?;
    run(&mut driver)?;
    assert_eq!(named(&driver, Zone::Graveyard(pid(0)), "Plague Reaver"), 1);
    driver.idle_until(2, Step::Draw)?;
    let reaver = driver.id_of("Plague Reaver")?;
    assert_eq!(
        mtg_engine::characteristics::controller_of(driver.state(), reaver),
        Some(pid(1))
    );
    Ok(())
}

#[test]
fn a_delayed_trigger_that_is_the_first_step_keeps_the_target_it_names() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(free("saffi_eriksdotter"))])
            .battlefield(0, [ready(free_creature("Hero", 3, 3))]),
    )?;
    driver.begin_activation("Saffi Eriksdotter")?;
    if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
        driver.choose_targets(&[driver.target_named("Hero")?])?;
    }
    run(&mut driver)?;
    let object = driver.id_of("Hero")?;
    driver.manual(ManualAction::Move {
        object,
        to: ManualZone::Graveyard,
    })?;
    run(&mut driver)?;
    assert_eq!(named(&driver, Zone::Battlefield, "Hero"), 1);
    Ok(())
}

#[test]
fn sothera_gives_back_a_card_it_exiled_after_it_is_sacrificed() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(free("sothera_the_supervoid"))])
            .battlefield(0, [ready(free_creature("Hero", 3, 3))])
            .battlefield(1, [ready(free_creature("Prey", 1, 1))]),
    )?;
    let object = driver.id_of("Hero")?;
    driver.manual(ManualAction::Move {
        object,
        to: ManualZone::Graveyard,
    })?;
    run(&mut driver)?;
    assert_eq!(named(&driver, Zone::Exile, "Prey"), 1);
    driver.idle_until(1, Step::End)?;
    run(&mut driver)?;
    let prey = driver.id_of("Prey")?;
    assert_eq!(
        mtg_engine::characteristics::controller_of(driver.state(), prey),
        Some(pid(0))
    );
    Ok(())
}

#[rstest]
#[case::its_mana_later("mana_sculpt", "Mana Sculpt", 3)]
#[case::no_card_for_a_spell_paid_in_full("unravel", "Unravel", 0)]
fn the_mana_spent_on_a_countered_spell_is_read_before_it_is_countered(
    #[case] slug: &str,
    #[case] name: &str,
    #[case] mana: u32,
) -> Result<(), ScriptError> {
    let mut wizard = (*free_creature("Mage", 1, 1)).clone();
    wizard.subtypes = vec![Subtype("Wizard".into())];
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(Arc::new(wizard))])
            .hand(0, [creature("Ogre", 3, &[], 3, 3), free(slug)]),
    )?;
    driver.cast("Ogre")?;
    driver.begin_cast(name)?;
    let spell = driver.state().object(driver.state().stack()[0]).unwrap();
    let spell = Target::Object(spell.reference());
    driver.choose_targets(&[spell])?;
    run(&mut driver)?;
    driver.idle_until(1, Step::Main2)?;
    run(&mut driver)?;
    assert_eq!(driver.state().player(pid(0)).unwrap().mana().total(), mana);
    assert_eq!(hand(&driver, 0), 0);
    Ok(())
}

#[rstest]
#[case::untapped(false)]
#[case::tapped(true)]
fn johan_lets_the_others_attack_untapped_only_while_he_is_untapped(
    #[case] turned: bool,
) -> Result<(), ScriptError> {
    let johan = free("johan");
    let johan = if turned { tapped(johan) } else { ready(johan) };
    let mut driver = Driver::from_scenario(
        table(2).battlefield(0, [johan, ready(free_creature("Hero", 3, 3))]),
    )?;
    for _ in 0..20 {
        if matches!(driver.decision()?.kind, DecisionKind::DeclareAttackers(_)) {
            break;
        }
        let answer = eager(&driver);
        driver.answer(answer)?;
    }
    driver.attack(&[("Hero", 1)])?;
    assert_eq!(is_tapped(&driver, "Hero"), turned);
    Ok(())
}

#[test]
fn jailbreak_returns_your_card_beside_theirs() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .graveyard(
                0,
                [
                    creature("Mine", 2, &[], 2, 2),
                    creature("Big", 5, &[], 5, 5),
                ],
            )
            .graveyard(1, [creature("Theirs", 3, &[], 3, 3)])
            .hand(0, [free("jailbreak")]),
    )?;
    driver.begin_cast("Jailbreak")?;
    run(&mut driver)?;
    for (name, back) in [("Mine", 1), ("Theirs", 1), ("Big", 0)] {
        assert_eq!(named(&driver, Zone::Battlefield, name), back, "{name}");
    }
    Ok(())
}

#[test]
fn a_reflexive_trigger_compares_its_target_with_what_the_step_before_named()
-> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(free_creature("Tapped One", 2, 2))])
            .battlefield(
                1,
                [
                    ready(free_creature("Big", 5, 5)),
                    ready(free_creature("Small", 2, 1)),
                ],
            )
            .hand(0, [free("nihiloor")]),
    )?;
    driver.begin_cast("Nihiloor")?;
    run(&mut driver)?;
    let owner = |name: &str| {
        mtg_engine::characteristics::controller_of(driver.state(), driver.id_of(name).unwrap())
    };
    assert_eq!(owner("Small"), Some(pid(0)));
    assert_eq!(owner("Big"), Some(pid(1)));
    Ok(())
}

#[test]
fn a_reflexive_trigger_with_a_target_of_its_own_does_not_read_the_spells_target()
-> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .graveyard(0, [creature("Hero", 3, &[], 4, 4)])
            .battlefield(1, [ready(free_creature("Foe", 2, 3))])
            .hand(0, [free("back_for_more")]),
    )?;
    driver.begin_cast("Back for More")?;
    run(&mut driver)?;
    assert_eq!(named(&driver, Zone::Battlefield, "Hero"), 1);
    assert_eq!(named(&driver, Zone::Graveyard(pid(1)), "Foe"), 1);
    Ok(())
}
