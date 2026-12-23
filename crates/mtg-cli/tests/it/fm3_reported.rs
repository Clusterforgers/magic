//! Goal: the cards players marked to fix play as their Oracle text and rulings say: each draw of a batch meets a draw replacement alone (CR 121.2), a player is offered only the options they can carry out (CR 608.2d), a cost before "if you do" is paid in full or not at all (CR 118.12), and Eumidian Wastewaker, Dawnhand Dissident, Stolen Strategy and Vines of Vastwood do what they print, at two and four seats with the near misses beside them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::GameResult;
use mtg_engine::characteristics::{characteristics, controller_of};
use mtg_engine::choose::{
    CardsChoice, CostsChoice, OptionChoice, Target, TargetChoice, YesNoChoice,
};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{bear, creature, forest, island, mountain, plains, swamp};
use mtg_testkit::corpus::card;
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

/// The names of the cards in `zone`.
fn names(driver: &Driver, zone: Zone) -> Vec<String> {
    driver
        .state()
        .zone(zone)
        .iter()
        .map(|id| driver.state().object(*id).unwrap().card().name.clone())
        .collect()
}

fn named(driver: &Driver, zone: Zone, name: &str) -> usize {
    names(driver, zone)
        .iter()
        .filter(|held| *held == name)
        .count()
}

fn life(driver: &Driver, seat: usize) -> i32 {
    driver.state().player(pid(seat)).unwrap().life()
}

/// The counters of `kind` on the permanent `name`.
fn held(driver: &Driver, name: &str, kind: &CounterKind) -> u32 {
    let id = driver.id_of(name).unwrap();
    let object = driver.state().object(id).unwrap();
    object
        .permanent()
        .and_then(|permanent| permanent.counters().find(|(held, _)| *held == kind))
        .map_or(0, |(_, count)| count)
}

/// The cards the player with priority may cast now.
fn castable(driver: &Driver) -> Vec<String> {
    let Ok(DecisionKind::Priority(options)) = driver.decision().map(|decision| &decision.kind)
    else {
        return Vec::new();
    };
    options
        .castable
        .iter()
        .map(|id| driver.state().object(*id).unwrap().card().name.clone())
        .collect()
}

/// Every seat holds eight Islands in its library.
fn libraries(mut scenario: Scenario, seats: usize) -> Scenario {
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..8).map(|_| island()).collect::<Vec<_>>());
    }
    scenario
}

fn settled(driver: &Driver) -> bool {
    matches!(
        driver.decision().map(|decision| &decision.kind),
        Ok(DecisionKind::Priority(_))
    ) && driver.state().stack().is_empty()
}

/// Answers until the stack is empty at a priority, the game ends or `stop` holds: targets the first legal ones, cards
/// the first ones it takes, options the first, yes to every question, mana paid automatically, priority passed. Returns
/// who chose between options and among how many.
fn run_until(
    driver: &mut Driver,
    stop: impl Fn(&Driver) -> bool,
) -> Result<Vec<(PlayerId, usize)>, ScriptError> {
    let mut chosen = Vec::new();
    for _ in 0..60 {
        if driver.decision().is_err() || stop(driver) {
            return Ok(chosen);
        }
        let decision = driver.decision()?.clone();
        let answer = match &decision.kind {
            DecisionKind::ChooseTargets(options) => Answer::ChooseTargets(TargetChoice::Targets(
                options
                    .legal
                    .iter()
                    .copied()
                    .take(options.min.max(1) as usize)
                    .collect(),
            )),
            DecisionKind::ChooseCards(options) => Answer::ChooseCards(CardsChoice(
                options
                    .from
                    .iter()
                    .copied()
                    .take(options.min.max(1) as usize)
                    .collect(),
            )),
            DecisionKind::ChooseOption(options) => {
                chosen.push((decision.player, options.options.len()));
                Answer::ChooseOption(OptionChoice(0))
            }
            DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(true)),
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer)?;
    }
    panic!("the scenario did not settle");
}

fn run_out(driver: &mut Driver) -> Result<(), ScriptError> {
    run_until(driver, settled).map(drop)
}

/// Seat 0 casts Sign in Blood on itself with `permanent` on its side, `library` cards in its library and `other`
/// cards in hand beside it: whether it won, then its hand and its life.
fn sign_in_blood(
    seats: usize,
    permanent: Arc<CardDefinition>,
    library: usize,
    other: usize,
) -> Result<(bool, usize, i32), ScriptError> {
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .hand(
            0,
            std::iter::once(card("Sign in Blood").unwrap())
                .chain((0..other).map(|_| plains()))
                .collect::<Vec<_>>(),
        )
        .battlefield(0, [ready(permanent), ready(swamp()), ready(swamp())])
        .library(0, (0..library).map(|_| island()).collect::<Vec<_>>());
    for seat in 1..seats {
        scenario = scenario.library(seat, (0..8).map(|_| island()).collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast_at("Sign in Blood", &[Target::Player(pid(0))])?;
    run_out(&mut driver)?;
    Ok((
        driver.state().result() == Some(GameResult::Winner(pid(0))),
        driver.state().zone(Zone::Hand(pid(0))).len(),
        life(&driver, 0),
    ))
}

#[rstest]
#[case::the_second_draw_finds_the_library_empty(2, 1, true)]
#[case::four_seats(4, 1, true)]
#[case::two_cards_for_two_draws(2, 2, false)]
fn laboratory_maniac_wins_when_a_later_draw_of_a_batch_finds_the_library_empty(
    #[case] seats: usize,
    #[case] library: usize,
    #[case] won: bool,
) -> Result<(), ScriptError> {
    let (wins, _, _) = sign_in_blood(seats, card("Laboratory Maniac").unwrap(), library, 0)?;
    assert_eq!(wins, won);
    Ok(())
}

#[rstest]
#[case::scrivener_with_an_empty_hand(card("Blood Scrivener").unwrap(), 0, 3, 17)]
#[case::scrivener_with_a_card_held(card("Blood Scrivener").unwrap(), 1, 3, 18)]
#[case::phial_with_an_empty_hand(strict("phial_of_galadriel"), 0, 3, 18)]
#[case::phial_with_a_card_held(strict("phial_of_galadriel"), 1, 3, 18)]
fn a_draw_while_the_hand_is_empty_is_judged_after_the_draws_before_it(
    #[case] permanent: Arc<CardDefinition>,
    #[case] other: usize,
    #[case] hand: usize,
    #[case] left: i32,
) -> Result<(), ScriptError> {
    for seats in [2, 4] {
        let (_, held, life) = sign_in_blood(seats, permanent.clone(), 8, other)?;
        assert_eq!((held, life), (hand, left), "at {seats} seats");
    }
    Ok(())
}

#[rstest]
#[case::more_than_it_holds(6, false, 5)]
#[case::all_it_holds(5, true, 0)]
#[case::fewer_than_it_holds(3, true, 2)]
fn magnanimous_magistrate_returns_a_creature_only_by_removing_all_the_counters_it_asks(
    #[case] value: u32,
    #[case] returned: bool,
    #[case] left: u32,
) -> Result<(), ScriptError> {
    let reprieve = CounterKind::Other("reprieve".into());
    let mut driver = Driver::from_scenario(libraries(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .battlefield(
                0,
                [
                    with_counters(ready(strict("magnanimous_magistrate")), reprieve.clone(), 5),
                    ready(creature("Dying", value, &[], 2, 2)),
                    ready(mountain()),
                ],
            )
            .hand(0, [card("Lightning Bolt").unwrap()]),
        2,
    ))?;
    let dying = driver.id_of("Dying")?;
    let reference = driver.state().object(dying).unwrap().reference();
    driver.cast_at("Lightning Bolt", &[Target::Object(reference)])?;
    run_out(&mut driver)?;
    assert_eq!(named(&driver, Zone::Battlefield, "Dying") == 1, returned);
    assert_eq!(held(&driver, "Magnanimous Magistrate", &reprieve), left);
    Ok(())
}

#[rstest]
#[case::empty_handed(0, 0, 1)]
#[case::holding_a_card(1, 2, 2)]
fn eumidian_wastewaker_offers_the_defending_player_only_what_they_can_do(
    #[case] cards: usize,
    #[case] offered: usize,
    #[case] permanents: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(libraries(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .battlefield(0, [ready(strict("eumidian_wastewaker"))])
            .hand(0, [plains()])
            .battlefield(1, [ready(forest()), ready(bear())])
            .hand(1, (0..cards).map(|_| mountain()).collect::<Vec<_>>()),
        2,
    ))?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Eumidian Wastewaker", 1)])?;
    let asked = run_until(&mut driver, |driver| {
        matches!(
            driver.decision().map(|decision| &decision.kind),
            Ok(DecisionKind::DeclareBlockers(_))
        )
    })?;
    let defender: Vec<usize> = asked
        .iter()
        .filter(|(player, _)| *player == pid(1))
        .map(|(_, offered)| *offered)
        .collect();
    assert_eq!(
        defender.iter().sum::<usize>(),
        offered,
        "the options the defending player was asked between"
    );
    assert_eq!(
        driver
            .state()
            .zone(Zone::Battlefield)
            .iter()
            .filter(|id| controller_of(driver.state(), **id) == Some(pid(1)))
            .count(),
        permanents
    );
    // Seat 0 discarded its Plains, and the defender put a land into the graveyard either way: two cards are drawn.
    assert_eq!(driver.state().zone(Zone::Hand(pid(0))).len(), 2);
    Ok(())
}

#[rstest]
#[case::two_seats(2)]
#[case::four_seats(4)]
fn eumidian_wastewaker_encore_makes_a_copy_for_each_opponent(
    #[case] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(libraries(
        Scenario::new(seats)
            .at(1, 0, Step::Main1)
            .graveyard(0, [strict("eumidian_wastewaker")])
            .battlefield(0, (0..8).map(|_| ready(swamp()))),
        seats,
    ))?;
    driver.begin_activation("Eumidian Wastewaker")?;
    run_out(&mut driver)?;
    assert_eq!(
        named(&driver, Zone::Battlefield, "Eumidian Wastewaker"),
        seats - 1
    );
    assert_eq!(names(&driver, Zone::Exile), ["Eumidian Wastewaker"]);
    Ok(())
}

#[rstest]
#[case::three_counters_left(5, true)]
#[case::two_counters_left(4, false)]
fn dawnhand_dissident_casts_a_creature_it_exiled_by_removing_three_counters(
    #[case] start: u32,
    #[case] cast: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(libraries(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .battlefield(
                0,
                [
                    ready(strict("dawnhand_dissident")),
                    with_counters(ready(bear()), CounterKind::PlusOnePlusOne, start),
                    ready(forest()),
                    ready(forest()),
                    ready(forest()),
                    ready(forest()),
                ],
            )
            .graveyard(0, [creature("Wurm", 3, &[Color::Green], 6, 4)]),
        2,
    ))?;
    driver.begin_ability("Dawnhand Dissident", 1)?;
    // Blight 2 goes on the Bears, whose +1/+1 counters take the -1/-1 counters away.
    let bears = driver.id_of("Grizzly Bears")?;
    let DecisionKind::ChooseCards(_) = &driver.decision()?.kind else {
        panic!("the blight was expected to ask for a creature");
    };
    driver.answer(Answer::ChooseCards(CardsChoice(vec![bears])))?;
    run_out(&mut driver)?;
    assert_eq!(names(&driver, Zone::Exile), ["Wurm"]);
    assert_eq!(castable(&driver).contains(&"Wurm".to_owned()), cast);
    if cast {
        driver.begin_cast("Wurm")?;
        run_out(&mut driver)?;
        assert_eq!(named(&driver, Zone::Battlefield, "Wurm"), 1);
        assert_eq!(
            held(&driver, "Grizzly Bears", &CounterKind::PlusOnePlusOne),
            0
        );
    }
    Ok(())
}

#[rstest]
#[case::two_seats(2)]
#[case::four_seats(4)]
fn stolen_strategy_exiles_the_top_card_of_each_opponents_library_to_cast(
    #[case] seats: usize,
) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Untap)
        .battlefield(
            0,
            [
                ready(card("Stolen Strategy").unwrap()),
                ready(mountain()),
                ready(mountain()),
            ],
        )
        .library(0, (0..8).map(|_| island()).collect::<Vec<_>>());
    for seat in 1..seats {
        scenario = scenario.library(
            seat,
            [creature(&format!("Ox {seat}"), 1, &[Color::White], 2, 2)],
        );
    }
    let mut driver = Driver::from_scenario(scenario)?;
    run_until(&mut driver, |driver| {
        driver.state().turn().step() == Step::Main1
    })?;
    let oxen: Vec<String> = (1..seats).map(|seat| format!("Ox {seat}")).collect();
    let mut exiled = names(&driver, Zone::Exile);
    exiled.sort();
    assert_eq!(exiled, oxen);
    assert!(oxen.iter().all(|ox| castable(&driver).contains(ox)));
    // Two Mountains pay {1}{W}: the mana is spent as though it were any color.
    driver.begin_cast("Ox 1")?;
    run_out(&mut driver)?;
    let ox = driver.id_of("Ox 1")?;
    assert_eq!(controller_of(driver.state(), ox), Some(pid(0)));
    Ok(())
}

/// Whether the player with priority may target the creature `name` with the spell `spell` in hand; backs out after.
fn may_target(driver: &mut Driver, spell: &str, name: &str) -> Result<bool, ScriptError> {
    let target: ObjectId = driver.id_of(name)?;
    driver.begin_cast(spell)?;
    let DecisionKind::ChooseTargets(options) = &driver.decision()?.kind else {
        panic!("{spell} was expected to ask for its target");
    };
    let legal = options
        .legal
        .iter()
        .any(|legal| matches!(legal, Target::Object(object) if object.id == target));
    driver.answer(Answer::ChooseTargets(TargetChoice::Cancel))?;
    Ok(legal)
}

#[rstest]
#[case::on_its_casters_creature_kicked(0, true)]
#[case::on_its_casters_creature(0, false)]
#[case::on_an_opponents_creature(1, false)]
fn vines_of_vastwood_stops_only_its_casters_opponents_from_targeting(
    #[case] holder: usize,
    #[case] kicked: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(libraries(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .hand(
                0,
                [strict("vines_of_vastwood"), card("Giant Growth").unwrap()],
            )
            .battlefield(0, (0..3).map(|_| ready(forest())))
            .battlefield(holder, [ready(creature("Wurm", 3, &[Color::Green], 6, 4))])
            .battlefield(1 - holder, [ready(bear())])
            .hand(1, [card("Lightning Bolt").unwrap()])
            .battlefield(1, [ready(mountain())]),
        2,
    ))?;
    let wurm = driver.id_of("Wurm")?;
    let reference = driver.state().object(wurm).unwrap().reference();
    driver.begin_cast("Vines of Vastwood")?;
    if let DecisionKind::ChooseCosts(_) = &driver.decision()?.kind {
        let kicker = if kicked { vec![0] } else { Vec::new() };
        driver.answer(Answer::ChooseCosts(CostsChoice::Costs(kicker)))?;
    }
    driver.answer(Answer::ChooseTargets(TargetChoice::Targets(vec![
        Target::Object(reference),
    ])))?;
    run_out(&mut driver)?;
    let power = characteristics(driver.state(), wurm).unwrap().power;
    assert_eq!(power, Some(if kicked { 10 } else { 6 }));
    assert!(
        may_target(&mut driver, "Giant Growth", "Wurm")?,
        "its caster still may"
    );
    driver.pass()?;
    assert_eq!(driver.decision()?.player, pid(1));
    assert!(
        !may_target(&mut driver, "Lightning Bolt", "Wurm")?,
        "an opponent may not, whoever controls the creature"
    );
    assert!(may_target(&mut driver, "Lightning Bolt", "Grizzly Bears")?);
    Ok(())
}

#[rstest]
#[case::two_seats(2, false)]
#[case::four_seats(4, false)]
#[case::four_seats_under_rest_in_peace(4, true)]
fn dark_deal_draws_one_fewer_than_each_player_discarded(
    #[case] seats: usize,
    #[case] exiled: bool,
) -> Result<(), ScriptError> {
    // Seat n holds n + 1 cards beside Dark Deal; a discard Rest in Peace exiles is still a discard.
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .hand(0, [strict("dark_deal"), plains()])
        .battlefield(0, (0..3).map(|_| ready(swamp())));
    if exiled {
        scenario = scenario.battlefield(0, [ready(card("Rest in Peace").unwrap())]);
    }
    for seat in 1..seats {
        scenario = scenario.hand(seat, (0..=seat).map(|_| plains()).collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(libraries(scenario, seats))?;
    driver.cast("Dark Deal")?;
    run_out(&mut driver)?;
    for seat in 0..seats {
        assert_eq!(
            driver.state().zone(Zone::Hand(pid(seat))).len(),
            seat,
            "seat {seat}"
        );
        assert_eq!(named(&driver, Zone::Hand(pid(seat)), "Island"), seat);
    }
    Ok(())
}
