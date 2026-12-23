//! Goal: drafts a clause-by-clause reading found playing other than printed play as printed, one scenario table per cause: triggers for all players at once, "whenever you attack", a spell picked among several, counters past a number, and steps a draft left out.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::ids::PlayerId;
use mtg_core::mana::ManaType;
use mtg_engine::characteristics::controller_of;
use mtg_engine::choose::{CardsChoice, OptionChoice, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::events::Event;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{burn, creature, forest, free_creature, island, mountain, plains, swamp};
use mtg_testkit::{Driver, Scenario, ScriptError, ready, with_counters};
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

fn body(name: &str, power: i32) -> Arc<CardDefinition> {
    creature(name, 1, &[], power, 5)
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

fn hand(driver: &Driver, seat: usize) -> usize {
    driver.state().zone(Zone::Hand(pid(seat))).len()
}

fn counters(driver: &Driver, name: &str, kind: &CounterKind) -> u32 {
    let id = driver.id_of(name).unwrap();
    driver
        .state()
        .object(id)
        .unwrap()
        .permanent()
        .map_or(0, |held| held.counters_of(kind))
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

/// How a run answers: yes to so many questions and no after, and the card to pick where it is offered.
#[derive(Clone, Copy)]
struct Way {
    yes: usize,
    pick: Option<&'static str>,
}

const WILLING: Way = Way {
    yes: usize::MAX,
    pick: None,
};

/// Answers until the stack is empty at a priority or `stop`, the first legal targets and options otherwise, and gives the
/// events back.
fn run_until(
    driver: &mut Driver,
    way: Way,
    stop: impl Fn(&Driver) -> bool,
) -> Result<Vec<Event>, ScriptError> {
    let mut events = Vec::new();
    let mut asked = 0;
    for _ in 0..200 {
        let Ok(decision) = driver.decision().cloned() else {
            return Ok(events);
        };
        if matches!(decision.kind, DecisionKind::Priority(_))
            && driver.state().stack().is_empty()
            && stop(driver)
        {
            return Ok(events);
        }
        let answer = match &decision.kind {
            DecisionKind::ChooseTargets(options) => Answer::ChooseTargets(TargetChoice::Targets(
                options
                    .legal
                    .iter()
                    .copied()
                    .take(options.min.max(1) as usize)
                    .collect(),
            )),
            DecisionKind::ChooseCards(options) => {
                let wanted = options.from.iter().copied().find(|id| {
                    way.pick
                        .is_some_and(|name| driver.state().object(*id).unwrap().card().name == name)
                });
                Answer::ChooseCards(CardsChoice(match wanted {
                    // A cost of several cards ("collect evidence"): everything there is.
                    _ if options.can_cancel && options.min < options.max => options.from.clone(),
                    Some(card) if options.max == 1 => vec![card],
                    _ => options
                        .from
                        .iter()
                        .copied()
                        .take(options.min.max(1) as usize)
                        .collect(),
                }))
            }
            DecisionKind::ChooseOption(_) => Answer::ChooseOption(OptionChoice(0)),
            DecisionKind::YesNo(_) => {
                asked += 1;
                Answer::YesNo(YesNoChoice(asked <= way.yes))
            }
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => Driver::passive_answer(&decision),
        };
        events.extend(driver.answer(answer)?);
    }
    panic!("the scenario did not settle at {:?}", driver.decision());
}

fn run(driver: &mut Driver, way: Way) -> Result<Vec<Event>, ScriptError> {
    run_until(driver, way, |_| true)
}

/// How many abilities of the permanent `name` triggered among `events`.
fn triggered(driver: &Driver, events: &[Event], name: &str) -> usize {
    events
        .iter()
        .filter(|event| match event {
            Event::AbilityTriggered(found) => driver
                .state()
                .object(found.source.id)
                .is_some_and(|source| source.card().name == name),
            _ => false,
        })
        .count()
}

/// Attacks with `attacks` from seat 0's beginning of combat and plays to the end of the turn's combat.
fn fight(driver: &mut Driver, attacks: &[(&str, usize)]) -> Result<Vec<Event>, ScriptError> {
    driver.pass_until(Step::DeclareAttackers)?;
    let mut events = driver.attack(attacks)?;
    events.extend(run_until(driver, WILLING, |driver| {
        driver.state().turn().step() == Step::Main2
    })?);
    Ok(events)
}

const ONE: &[(&str, usize)] = &[("Ann", 1)];
const TWO: &[(&str, usize)] = &[("Ann", 1), ("Bob", 2)];
const THREE: &[(&str, usize)] = &[("Ann", 1), ("Bob", 2), ("Cid", 3)];

#[rstest]
fn damage_to_or_an_attack_on_several_players_is_one_event(
    #[values(
        "contaminant_grafter",
        "the_destined_thief",
        "hordewing_skaab",
        "zurzoth_chaos_rider"
    )]
    slug: &str,
    #[values((2, ONE), (4, ONE), (4, TWO), (4, THREE))] at: (usize, &[(&str, usize)]),
) -> Result<(), ScriptError> {
    let (seats, attacks) = at;
    let watcher = strict(slug);
    let name = watcher.name.clone();
    // Attackers of the subtypes the cards name.
    let fighter = |name: &str| {
        let card = (*body(name, 2)).clone();
        ready(Arc::new(card.with_subtype("Zombie").with_subtype("Devil")))
    };
    let mut driver = Driver::from_scenario(
        table(seats, &[])
            .battlefield(0, [ready(watcher)])
            .battlefield(0, ["Ann", "Bob", "Cid"].map(fighter)),
    )?;
    let events = fight(&mut driver, attacks)?;
    // Each opponent Zurzoth makes draw outside their own turn draws their first card, its other ability.
    let others = if slug == "zurzoth_chaos_rider" {
        attacks.len()
    } else {
        0
    };
    assert_eq!(triggered(&driver, &events, &name), 1 + others);
    if slug == "hordewing_skaab" {
        // As many cards as players were hurt, and as many discarded.
        assert_eq!(hand(&driver, 0), 0);
        assert_eq!(
            driver.state().zone(Zone::Graveyard(pid(0))).len(),
            attacks.len()
        );
    }
    if slug == "zurzoth_chaos_rider" {
        for seat in 1..seats {
            assert_eq!(
                driver.state().zone(Zone::Graveyard(pid(seat))).len(),
                usize::from(attacks.iter().any(|(_, at)| *at == seat)),
                "seat {seat} draws and discards only when attacked"
            );
        }
    }
    Ok(())
}

#[rstest]
#[case::one_point(1, 1)]
#[case::two_points(2, 0)]
fn ob_nixilis_counts_only_opponents_who_lose_exactly_one_life(
    #[case] power: i32,
    #[case] times: usize,
) -> Result<(), ScriptError> {
    for attacks in [ONE, TWO, THREE] {
        let mut driver = Driver::from_scenario(
            table(4, &[])
                .battlefield(0, [ready(strict("ob_nixilis_captive_kingpin"))])
                .battlefield(
                    0,
                    ["Ann", "Bob", "Cid"].map(|name| ready(body(name, power))),
                ),
        )?;
        let events = fight(&mut driver, attacks)?;
        assert_eq!(
            triggered(&driver, &events, "Ob Nixilis, Captive Kingpin"),
            times
        );
    }
    Ok(())
}

#[rstest]
fn whenever_you_attack_is_once_for_each_attack_a_planeswalker_too(
    #[values(
        "campsite_cuisine",
        "commander_liara_portyr",
        "dooms_time_platform",
        "doors_of_durin",
        "dyadrine_synthesis_amalgam",
        "mishra_claimed_by_gix",
        "three_dog_galaxy_news_dj",
        "undercellar_sweep",
        "within_range"
    )]
    slug: &str,
    #[values(Some(ONE), Some(THREE), None)] attacks: Option<&[(&str, usize)]>,
) -> Result<(), ScriptError> {
    let watcher = strict(slug);
    let name = watcher.name.clone();
    let mut driver = Driver::from_scenario(
        table(4, &[island, island])
            .battlefield(0, [ready(watcher)])
            .battlefield(0, ["Ann", "Bob", "Cid"].map(|name| ready(body(name, 2))))
            .battlefield(
                1,
                [with_counters(
                    ready(mtg_testkit::cards::walker("Walker", 3)),
                    CounterKind::Loyalty,
                    4,
                )],
            )
            .graveyard(0, [free_creature("Relic", 1, 1)]),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    let mut events = match attacks {
        Some(attacks) => driver.attack(attacks)?,
        None => driver.attack_planeswalkers(&[("Ann", "Walker")])?,
    };
    events.extend(run(&mut driver, WILLING)?);
    // Undercellar Sweep asks for the initiative, which nobody has here.
    let times = usize::from(slug != "undercellar_sweep");
    assert_eq!(triggered(&driver, &events, &name), times);
    if slug == "within_range" {
        // Each opponent loses 1 life for each creature attacking them.
        for seat in 1..4 {
            let at = attacks.map_or(0, |attacks| {
                attacks.iter().filter(|(_, at)| *at == seat).count()
            });
            assert_eq!(life(&driver, seat), 20 - i32::try_from(at).unwrap());
        }
    }
    Ok(())
}

#[rstest]
#[case::two_with_counters(2, 1)]
#[case::one_with_a_counter(1, 0)]
fn dyadrine_pays_with_two_creatures_or_not_at_all(
    #[case] with: usize,
    #[case] robots: usize,
) -> Result<(), ScriptError> {
    let fighters = ["Ann", "Bob"].into_iter().enumerate().map(|(at, name)| {
        with_counters(
            ready(body(name, 2)),
            CounterKind::PlusOnePlusOne,
            u32::from(at < with),
        )
    });
    let mut driver = Driver::from_scenario(
        table(2, &[])
            .battlefield(0, [ready(strict("dyadrine_synthesis_amalgam"))])
            .battlefield(0, fighters.collect::<Vec<_>>()),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(ONE)?;
    run(&mut driver, WILLING)?;
    assert_eq!(named(&driver, Zone::Battlefield, "Robot"), robots);
    assert_eq!(hand(&driver, 0), robots);
    assert_eq!(
        counters(&driver, "Ann", &CounterKind::PlusOnePlusOne),
        u32::from(robots == 0)
    );
    Ok(())
}

#[rstest]
#[case::the_first("Zap", 19, 20)]
#[case::the_second("Bolt", 17, 20)]
fn a_spell_from_hand_is_picked_among_all_that_fit(
    #[case] pick: &'static str,
    #[case] theirs: i32,
    #[case] mine: i32,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[island, island, island, island])
            .battlefield(1, [ready(creature("Ogre", 3, &[], 3, 3))])
            .hand(
                0,
                [
                    strict("press_the_enemy"),
                    burn("Zap", 1),
                    burn("Bolt", 3),
                    island(),
                ],
            ),
    )?;
    driver.begin_cast("Press the Enemy")?;
    driver.choose_targets(&[driver.target_named("Ogre")?])?;
    let foe = driver.target_player(1);
    while !(matches!(driver.decision()?.kind, DecisionKind::Priority(_))
        && driver.state().stack().is_empty())
    {
        let decision = driver.decision()?.clone();
        let answer = match &decision.kind {
            DecisionKind::ChooseCards(options) => {
                assert_eq!(options.from.len(), 2, "both spells and no land");
                assert_eq!(options.min, 0);
                let card = options
                    .from
                    .iter()
                    .copied()
                    .find(|id| driver.state().object(*id).unwrap().card().name == pick);
                Answer::ChooseCards(CardsChoice(card.into_iter().collect()))
            }
            DecisionKind::ChooseTargets(_) => {
                Answer::ChooseTargets(TargetChoice::Targets(vec![foe]))
            }
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer)?;
    }
    assert_eq!((life(&driver, 1), life(&driver, 0)), (theirs, mine));
    assert_eq!(named(&driver, Zone::Graveyard(pid(0)), pick), 1);
    assert_eq!(hand(&driver, 0), 2);
    Ok(())
}

#[test]
fn chandra_ablaze_casts_every_red_instant_and_sorcery_in_the_graveyard() -> Result<(), ScriptError>
{
    let red = |name: &str| {
        let mut card = (*burn(name, 2)).clone();
        card.color_indicator = Some([mtg_core::color::Color::Red].into_iter().collect());
        Arc::new(card)
    };
    let mut driver = Driver::from_scenario(
        table(2, &[])
            .battlefield(
                0,
                [with_counters(
                    ready(strict("chandra_ablaze")),
                    CounterKind::Loyalty,
                    7,
                )],
            )
            .graveyard(0, [red("Zap"), red("Bolt")]),
    )?;
    driver.begin_ability("Chandra Ablaze", 2)?;
    let events = run(&mut driver, WILLING)?;
    let cast = events
        .iter()
        .filter(|event| matches!(event, Event::SpellCast { .. }))
        .count();
    assert_eq!(cast, 2);
    Ok(())
}

#[rstest]
#[case::short_of_twelve(10, 1, 0)]
#[case::the_twelfth(11, 1, 7)]
fn midnight_clock_strikes_at_the_twelfth_counter(
    #[case] had: u32,
    #[case] times: usize,
    #[case] drawn: usize,
) -> Result<(), ScriptError> {
    let hour = CounterKind::Other("hour".into());
    let mut driver = Driver::from_scenario(table(2, &[island, island, island]).battlefield(
        0,
        [with_counters(
            ready(strict("midnight_clock")),
            hour.clone(),
            had,
        )],
    ))?;
    for _ in 0..times {
        driver.begin_activation("Midnight Clock")?;
        run(&mut driver, WILLING)?;
    }
    assert_eq!(hand(&driver, 0), drawn);
    Ok(())
}

/// The kinds of token copies Delina makes for a roll: one for each roll until one falls short of 15 or the player stops.
#[rstest]
#[case::rolls_again_while_it_may(usize::MAX)]
#[case::may_stop(0)]
fn delina_may_roll_again_on_fifteen_or_more(#[case] yes: usize) -> Result<(), ScriptError> {
    let mut again = 0;
    for seed in 0..24 {
        let mut driver = Driver::from_scenario(table(2, &[]).seed(seed).battlefield(
            0,
            [ready(strict("delina_wild_mage")), ready(body("Ann", 1))],
        ))?;
        driver.pass_until(Step::DeclareAttackers)?;
        let mut events = driver.attack(&[("Delina, Wild Mage", 1)])?;
        let ann = driver.target_named("Ann")?;
        if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
            events.extend(driver.choose_targets(&[ann])?);
        }
        events.extend(run(&mut driver, Way { yes, pick: None })?);
        let rolls: Vec<u32> = events
            .iter()
            .filter_map(|event| match event {
                Event::DieRolled { result, .. } => Some(*result),
                _ => None,
            })
            .collect();
        let (last, before) = rolls.split_last().unwrap();
        assert!(before.iter().all(|roll| *roll >= 15), "{rolls:?}");
        assert!(yes == 0 || *last < 15, "{rolls:?}");
        assert!(yes > 0 || before.is_empty(), "{rolls:?}");
        assert_eq!(named(&driver, Zone::Battlefield, "Ann"), 1 + rolls.len());
        again += before.len();
    }
    assert_eq!(again > 0, yes > 0, "some seed rolls 15 or more");
    Ok(())
}

#[rstest]
#[case::kept_at_once(0, 20)]
#[case::looked_at_twice_more(2, 18)]
fn lim_duls_vault_digs_for_one_life_each(
    #[case] yes: usize,
    #[case] left: i32,
) -> Result<(), ScriptError> {
    let names = (0..20)
        .map(|at| free_creature(&format!("C{at}"), 1, 1))
        .collect::<Vec<_>>();
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .battlefield(0, [ready(island()), ready(swamp())])
            .library(0, names)
            .library(1, [island()])
            .hand(0, [strict("lim_duls_vault")]),
    )?;
    let library = |driver: &Driver| -> Vec<String> {
        driver
            .state()
            .zone(Zone::Library(pid(0)))
            .iter()
            .map(|id| driver.state().object(*id).unwrap().card().name.clone())
            .collect()
    };
    // The five cards the player ends on, whichever end of the zone is the top.
    let before = library(&driver);
    driver.cast("Lim-Dûl's Vault")?;
    run(&mut driver, Way { yes, pick: None })?;
    assert_eq!(life(&driver, 0), left);
    let after = library(&driver);
    assert_eq!(after.len(), 20);
    let set = |cards: &[String]| {
        let mut cards = cards.to_vec();
        cards.sort();
        cards
    };
    let at = yes * 5;
    let from_first = set(&before[at..at + 5]) == set(&after[..5]);
    let from_last = set(&before[15 - at..20 - at]) == set(&after[15..]);
    assert!(from_first || from_last, "{before:?} {after:?}");
    Ok(())
}

#[rstest]
#[case::a_big_hand_goes(19, true)]
#[case::a_small_hand_stays(1, false)]
fn the_deck_of_many_things_discards_the_hand_at_zero_or_less(
    #[case] cards: usize,
    #[case] always: bool,
) -> Result<(), ScriptError> {
    let mut gone = 0;
    for seed in 0..12 {
        let mut driver = Driver::from_scenario(
            table(2, &[island, island])
                .seed(seed)
                .battlefield(0, [ready(strict("the_deck_of_many_things"))])
                .hand(0, (0..cards).map(|_| plains()).collect::<Vec<_>>()),
        )?;
        let mut events = driver.begin_ability("The Deck of Many Things", 0)?;
        events.extend(run(&mut driver, WILLING)?);
        let roll = events
            .iter()
            .find_map(|event| match event {
                Event::DieRolled { result, .. } => Some(*result),
                _ => None,
            })
            .unwrap();
        let empty = usize::try_from(roll).unwrap() <= cards;
        assert_eq!(hand(&driver, 0) == 0, empty, "rolled {roll}");
        gone += usize::from(empty);
    }
    assert!(!always || gone > 0);
    Ok(())
}

/// The permanent an ability comes from is destroyed with the ability; one of another type is no target.
#[rstest]
#[case::an_artifact("Midnight Clock", true)]
#[case::a_creature("Pinger", false)]
fn green_slime_destroys_the_permanent_whose_ability_it_counters(
    #[case] source: &str,
    #[case] countered: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[island, island, forest, forest, forest, forest])
            .battlefield(
                0,
                [
                    ready(strict("midnight_clock")),
                    ready(mtg_testkit::cards::pinger("Pinger", 1)),
                ],
            )
            .hand(0, [strict("green_slime")]),
    )?;
    driver.begin_activation(source)?;
    while !matches!(driver.decision()?.kind, DecisionKind::Priority(_)) {
        let foe = driver.target_player(1);
        if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
            driver.choose_targets(&[foe])?;
        } else {
            driver.answer(Answer::PayMana(PayChoice::Auto))?;
        }
    }
    driver.cast("Green Slime")?;
    run(&mut driver, WILLING)?;
    let left = usize::from(!countered);
    assert_eq!(named(&driver, Zone::Battlefield, source), left);
    assert_eq!(named(&driver, Zone::Battlefield, "Green Slime"), 1);
    Ok(())
}

#[rstest]
#[case::declined(0, 1, 0)]
#[case::one_counter(1, 0, 1)]
fn slippery_bogbonder_moves_any_number_of_counters(
    #[case] picks: usize,
    #[case] left: u32,
    #[case] moved: u32,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[forest, forest, forest, forest])
            .battlefield(
                0,
                [
                    with_counters(ready(body("Ann", 1)), CounterKind::PlusOnePlusOne, 1),
                    ready(body("Bob", 1)),
                ],
            )
            .hand(0, [strict("slippery_bogbonder")]),
    )?;
    driver.cast("Slippery Bogbonder")?;
    let bob = driver.target_named("Bob")?;
    let mut picked = 0;
    while !(matches!(driver.decision()?.kind, DecisionKind::Priority(_))
        && driver.state().stack().is_empty())
    {
        let decision = driver.decision()?.clone();
        let answer = match &decision.kind {
            DecisionKind::ChooseTargets(_) => {
                Answer::ChooseTargets(TargetChoice::Targets(vec![bob]))
            }
            DecisionKind::ChooseOption(options) => {
                picked += 1;
                // The last option stops.
                Answer::ChooseOption(OptionChoice(if picked <= picks {
                    0
                } else {
                    options.options.len() - 1
                }))
            }
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer)?;
    }
    assert_eq!(counters(&driver, "Ann", &CounterKind::PlusOnePlusOne), left);
    assert_eq!(
        counters(&driver, "Bob", &CounterKind::PlusOnePlusOne),
        moved
    );
    assert_eq!(
        counters(&driver, "Bob", &CounterKind::Other("hexproof".into())),
        1
    );
    Ok(())
}

/// A land of an opponent earthbent, or any that comes back, is under the control of the one who earthbent it.
#[rstest]
#[case::owned_by_another(1)]
#[case::owned(0)]
fn an_earthbent_land_comes_back_under_the_control_of_its_bender(
    #[case] owner: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[forest, mountain, mountain, mountain, mountain])
            .battlefield(owner, [ready(plains())])
            .hand(0, [strict("earthbending_lesson"), burn("Zap", 9)]),
    )?;
    if owner == 1 {
        let plains = driver.id_of("Plains")?;
        driver.manual(mtg_engine::manual::ManualAction::GiveControl {
            object: plains,
            to: pid(0),
        })?;
    }
    let land = driver.target_named("Plains")?;
    driver.begin_cast("Earthbending Lesson")?;
    driver.choose_targets(&[land])?;
    run(&mut driver, WILLING)?;
    let land = driver.target_named("Plains")?;
    driver.begin_cast("Zap")?;
    driver.choose_targets(&[land])?;
    run(&mut driver, WILLING)?;
    let back = driver.id_of("Plains")?;
    assert_eq!(controller_of(driver.state(), back), Some(pid(0)));
    Ok(())
}

#[rstest]
#[case::one_mana(false, &[ManaType::Green])]
#[case::two_mana(true, &[ManaType::Colorless])]
fn damping_sphere_changes_only_lands_that_make_two_or_more(
    #[case] two: bool,
    #[case] made: &[ManaType],
) -> Result<(), ScriptError> {
    let land = if two {
        strict("simic_growth_chamber")
    } else {
        forest()
    };
    let name = land.name.clone();
    let mut driver = Driver::from_scenario(
        table(2, &[])
            .battlefield(1, [ready(strict("damping_sphere"))])
            .battlefield(0, [ready(land)]),
    )?;
    driver.tap_for_mana(&name)?;
    let pool = driver.state().player(pid(0)).unwrap().mana();
    assert_eq!(pool.total() as usize, made.len());
    for kind in made {
        assert_eq!(pool.get(*kind), 1);
    }
    Ok(())
}

#[test]
fn cataclysm_keeps_an_artifact_creature_for_both_types() -> Result<(), ScriptError> {
    let golem = |name: &str| {
        let mut card = (*free_creature(name, 1, 1)).clone();
        card.types.insert(mtg_core::card::CardType::Artifact);
        ready(Arc::new(card))
    };
    let mut driver = Driver::from_scenario(
        table(2, &[plains, plains, plains, plains])
            .battlefield(0, [golem("Golem"), golem("Statue")])
            .hand(0, [strict("cataclysm")]),
    )?;
    driver.cast("Cataclysm")?;
    run(
        &mut driver,
        Way {
            pick: Some("Golem"),
            ..WILLING
        },
    )?;
    assert_eq!(named(&driver, Zone::Battlefield, "Golem"), 1);
    assert_eq!(named(&driver, Zone::Battlefield, "Statue"), 0);
    assert_eq!(named(&driver, Zone::Battlefield, "Plains"), 1);
    Ok(())
}

/// An opponent's attack is one event, however many players it is at.
#[rstest]
#[case::two_at_you(&[("Ann", 0), ("Bob", 0)], 17, 1)]
#[case::two_at_you_and_one_beside(&[("Ann", 0), ("Bob", 0), ("Cid", 2)], 17, 1)]
#[case::one_at_each(THREE, 20, 0)]
fn tomik_answers_an_attack_once(
    #[case] attacks: &[(&str, usize)],
    #[case] left: i32,
    #[case] drawn: usize,
) -> Result<(), ScriptError> {
    // Seat 0 attacks; Tomik is on the side of the seat the attack names 0 here, seat 3.
    let attacks: Vec<(&str, usize)> = attacks
        .iter()
        .map(|(name, seat)| (*name, if *seat == 0 { 3 } else { *seat }))
        .collect();
    let mut driver = Driver::from_scenario(
        table(4, &[])
            .battlefield(3, [ready(strict("tomik_wielder_of_law"))])
            .battlefield(0, ["Ann", "Bob", "Cid"].map(|name| ready(body(name, 1)))),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&attacks)?;
    run(&mut driver, WILLING)?;
    assert_eq!(life(&driver, 0), left);
    assert_eq!(hand(&driver, 3), drawn);
    Ok(())
}

#[rstest]
#[case::nobody_poisoned(&[], 0)]
#[case::one_attacked(&[1], 1)]
#[case::two_attacked(&[1, 2], 1)]
#[case::one_not_attacked(&[3], 0)]
fn norns_decree_draws_one_card_for_an_attack_on_poisoned_players(
    #[case] poisoned: &[usize],
    #[case] drawn: usize,
) -> Result<(), ScriptError> {
    let mut scenario = table(4, &[])
        .battlefield(1, [ready(strict("norns_decree"))])
        .battlefield(0, ["Ann", "Bob"].map(|name| ready(body(name, 1))));
    for seat in poisoned {
        scenario = scenario.counters(*seat, CounterKind::Poison, 1);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(TWO)?;
    run(&mut driver, WILLING)?;
    assert_eq!(hand(&driver, 0), drawn);
    Ok(())
}

#[rstest]
#[case::attack_a_player(false)]
#[case::attack_a_planeswalker(true)]
fn total_war_destroys_the_creatures_left_at_home(#[case] walker: bool) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[])
            .battlefield(0, [ready(strict("total_war"))])
            .battlefield(0, ["Ann", "Bob"].map(|name| ready(body(name, 1))))
            .battlefield(
                1,
                [
                    with_counters(
                        ready(mtg_testkit::cards::walker("Walker", 3)),
                        CounterKind::Loyalty,
                        4,
                    ),
                    ready(body("Dan", 1)),
                ],
            ),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    if walker {
        driver.attack_planeswalkers(&[("Ann", "Walker")])?;
    } else {
        driver.attack(ONE)?;
    }
    run(&mut driver, WILLING)?;
    assert_eq!(named(&driver, Zone::Battlefield, "Ann"), 1);
    assert_eq!(named(&driver, Zone::Battlefield, "Bob"), 0);
    assert_eq!(named(&driver, Zone::Battlefield, "Dan"), 1);
    Ok(())
}

/// A spell that targets only the Dragon is copied once for each other creature of the player who cast it.
#[rstest]
#[case::its_controller(0)]
#[case::an_opponent(1)]
fn mirrorwing_dragon_copies_for_the_casters_creatures(
    #[case] owner: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[mountain])
            .battlefield(owner, [ready(strict("mirrorwing_dragon"))])
            .battlefield(0, ["Ann", "Bob"].map(|name| ready(body(name, 1))))
            .battlefield(1, [ready(body("Dan", 1))])
            .hand(0, [burn("Zap", 1)]),
    )?;
    let dragon = driver.target_named("Mirrorwing Dragon")?;
    driver.begin_cast("Zap")?;
    driver.choose_targets(&[dragon])?;
    run(&mut driver, WILLING)?;
    for (name, damage) in [("Ann", 1), ("Bob", 1), ("Dan", 0), ("Mirrorwing Dragon", 1)] {
        let id = driver.id_of(name)?;
        assert_eq!(
            driver
                .state()
                .object(id)
                .unwrap()
                .permanent()
                .unwrap()
                .damage(),
            damage,
            "{name}"
        );
    }
    Ok(())
}

/// A creature that enters with counters is one whose counters are doubled.
#[rstest]
fn counters_are_doubled_as_the_permanent_enters(
    #[values("loading_zone", "the_earth_crystal")] slug: &str,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[forest, forest])
            .battlefield(0, [ready(strict(slug))])
            .hand(0, [strict("iron_apprentice")]),
    )?;
    driver.cast("Iron Apprentice")?;
    run(&mut driver, WILLING)?;
    assert_eq!(
        counters(&driver, "Iron Apprentice", &CounterKind::PlusOnePlusOne),
        2
    );
    Ok(())
}

#[test]
fn a_spell_cast_through_mission_briefing_is_exiled() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[island, island, mountain, mountain])
            .graveyard(0, [burn("Zap", 1)])
            .hand(0, [strict("mission_briefing")]),
    )?;
    driver.cast("Mission Briefing")?;
    run(&mut driver, WILLING)?;
    driver.begin_cast("Zap")?;
    let foe = driver.target_player(1);
    driver.choose_targets(&[foe])?;
    run(&mut driver, WILLING)?;
    assert_eq!(life(&driver, 1), 19);
    assert_eq!(named(&driver, Zone::Exile, "Zap"), 1);
    assert_eq!(named(&driver, Zone::Graveyard(pid(0)), "Zap"), 0);
    Ok(())
}

#[test]
fn sword_of_the_meek_comes_back_attached() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[])
            .graveyard(0, [strict("sword_of_the_meek")])
            .hand(0, [free_creature("Ann", 1, 1)]),
    )?;
    driver.cast("Ann")?;
    run(&mut driver, WILLING)?;
    let sword = driver.id_of("Sword of the Meek")?;
    let ann = driver.id_of("Ann")?;
    let held = driver
        .state()
        .object(sword)
        .unwrap()
        .permanent()
        .unwrap()
        .attached_to();
    assert_eq!(held.map(|host| host.id), Some(ann));
    Ok(())
}

/// A spell cast from among the cards exiled with the Vehicle ends on the bottom of its owner's library.
#[test]
fn kyloxs_voltstrider_puts_the_spell_it_casts_on_the_bottom_of_the_library()
-> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[mountain, island, island])
            .battlefield(0, [ready(strict("kyloxs_voltstrider"))])
            .battlefield(0, [ready(body("Ann", 9))])
            .graveyard(
                0,
                [
                    burn("Zap", 1),
                    burn("Bolt", 3),
                    creature("Ox", 5, &[], 5, 5),
                ],
            ),
    )?;
    // Collecting evidence makes the Vehicle a creature and exiles the cards with it.
    driver.begin_ability("Kylox's Voltstrider", 0)?;
    run(&mut driver, WILLING)?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Kylox's Voltstrider", 1)])?;
    run(
        &mut driver,
        Way {
            pick: Some("Bolt"),
            ..WILLING
        },
    )?;

    assert_eq!(
        life(&driver, 1) < 20 || life(&driver, 0) < 20,
        true,
        "it was cast: {:?}",
        driver
            .id_of("Bolt")
            .map(|id| driver.state().object(id).unwrap().zone())
    );
    assert_eq!(named(&driver, Zone::Library(pid(0)), "Bolt"), 1);
    assert_eq!(driver.state().zone(Zone::Library(pid(0))).len(), 9);
    assert_eq!(named(&driver, Zone::Graveyard(pid(0)), "Bolt"), 0);
    Ok(())
}

/// "Return this card to the battlefield, then ... it": the later step finds the permanent the card became.
#[test]
fn a_card_that_returns_itself_is_exiled_when_it_would_leave_again() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2, &[])
            .battlefield(0, (0..6).map(|_| ready(forest())).collect::<Vec<_>>())
            .battlefield(0, [ready(mountain())])
            .graveyard(0, [strict("llanowar_greenwidow")])
            .hand(0, [burn("Zap", 9)]),
    )?;
    let ability = driver.offered_abilities("Llanowar Greenwidow")?[0];
    driver.begin_ability("Llanowar Greenwidow", ability)?;
    // The Mountain is kept for the burn.
    driver.pay_tapping(&["Forest"; 6], 0)?;
    run(&mut driver, WILLING)?;
    let back = driver.target_named("Llanowar Greenwidow")?;
    driver.begin_cast("Zap")?;
    driver.choose_targets(&[back])?;
    run(&mut driver, WILLING)?;
    assert_eq!(named(&driver, Zone::Exile, "Llanowar Greenwidow"), 1);
    Ok(())
}

#[test]
fn a_card_that_returns_itself_attacking_attacks() -> Result<(), ScriptError> {
    let mut card = (*body("Ann", 2)).clone();
    card.supertypes.insert(mtg_core::card::Supertype::Legendary);
    let mut driver = Driver::from_scenario(
        table(2, &[swamp, swamp, swamp])
            .battlefield(0, [ready(Arc::new(card))])
            .graveyard(0, [strict("interceptor_shadows_hound")]),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(ONE)?;
    run(&mut driver, WILLING)?;
    assert_eq!(driver.state().combat().attackers().len(), 2);
    Ok(())
}

/// The Dragon paid for with the Orb's mana keeps hexproof through the opponents' turns and loses it in its controller's.
#[test]
fn jade_orb_gives_hexproof_until_your_next_turn() -> Result<(), ScriptError> {
    let dragon = Arc::new(
        CardDefinition::new("Wyrm")
            .with_type(mtg_core::card::CardType::Creature)
            .with_subtype("Dragon")
            .with_mana_cost(mtg_testkit::cards::cost(1, &[]))
            .with_power_toughness(3, 3),
    );
    let mut driver = Driver::from_scenario(
        table(2, &[])
            .battlefield(0, [ready(strict("jade_orb_of_dragonkind"))])
            .hand(0, [dragon]),
    )?;
    driver.tap_for_mana("Jade Orb of Dragonkind")?;
    driver.cast("Wyrm")?;
    run(&mut driver, WILLING)?;
    let hexproof = |driver: &Driver| {
        let wyrm = driver.id_of("Wyrm").unwrap();
        mtg_engine::keywords::has_keyword(
            driver.state(),
            wyrm,
            &mtg_cards::keyword::Keyword::Hexproof,
        )
    };
    assert_eq!(counters(&driver, "Wyrm", &CounterKind::PlusOnePlusOne), 1);
    assert!(hexproof(&driver));
    driver.idle_until(2, Step::Main1)?;
    assert!(hexproof(&driver), "in the opponent's turn");
    driver.idle_until(3, Step::Main1)?;
    assert!(!hexproof(&driver), "in its controller's next turn");
    Ok(())
}

/// "Target activated or triggered ability from an artifact source": the type is that of the source.
#[rstest]
#[case::tawnos_artifact("tawnos_urzas_apprentice", "Midnight Clock", true)]
#[case::tawnos_creature("tawnos_urzas_apprentice", "Pinger", false)]
#[case::scientist_artifact("scientist_supreme_of_a_i_m", "Midnight Clock", true)]
#[case::echo_artifact("echo_perceptive_prodigy", "Midnight Clock", false)]
#[case::echo_creature("echo_perceptive_prodigy", "Pinger", true)]
#[case::ouphe_artifact("brown_ouphe", "Midnight Clock", true)]
#[case::ouphe_creature("brown_ouphe", "Pinger", false)]
fn an_ability_is_a_target_by_the_type_of_its_source(
    #[case] slug: &str,
    #[case] source: &str,
    #[case] offered: bool,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let mut driver = Driver::from_scenario(
        table(
            2,
            &[
                island, island, island, mountain, mountain, forest, forest, forest,
            ],
        )
        .battlefield(
            0,
            [
                ready(strict("midnight_clock")),
                ready(mtg_testkit::cards::pinger("Pinger", 1)),
                ready(card),
            ],
        ),
    )?;
    driver.begin_activation(source)?;
    let foe = driver.target_player(1);
    if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
        driver.choose_targets(&[foe])?;
    }
    if matches!(driver.decision()?.kind, DecisionKind::PayMana(_)) {
        driver.pay_tapping(&["Island"; 3], 0)?;
    }
    assert_eq!(!driver.offered_abilities(&name)?.is_empty(), offered);
    Ok(())
}
