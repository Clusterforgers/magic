//! Goal: bots attack a planeswalker with as few creatures as take it out and the rest at the player, never when the
//! player dies, the blockers eat the attackers or the planeswalker is all but gone; they defeat their own battles, pay
//! what an attack costs, attack with what must, and block for their own planeswalkers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::value::CounterKind;
use mtg_core::ids::ObjectId;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, AttackOptions, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::{Engine, PresetPermanent};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::combat::{attack_candidates, quick_attack, safe_attack};
use mtg_testkit::brain::knobs::{Knobs, Rule, with_knobs};
use mtg_testkit::brain::{Level, Seen, brain};
use mtg_testkit::cards::{creature, forest};
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::scenario::{protected_by, tapped, with_counters};
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

type Attack = Vec<(ObjectId, AttackTarget)>;

/// The planeswalker `name` with `loyalty`.
fn walker(name: &str, loyalty: u32) -> PresetPermanent {
    with_counters(ready(card(name).unwrap()), CounterKind::Loyalty, loyalty)
}

/// `count` creatures of `size`/`size`.
fn bears(name: &str, count: usize, size: i32) -> Vec<PresetPermanent> {
    (0..count)
        .map(|at| ready(creature(&format!("{name} {at}"), 2, &[], size, size)))
        .collect()
}

/// Seat 0 about to attack with `mine` into `theirs` of seat 1, every seat at `life`.
fn table(
    seats: usize,
    life: i32,
    mine: Vec<PresetPermanent>,
    theirs: Vec<PresetPermanent>,
) -> Scenario {
    let scenario = Scenario::new(seats)
        .at(7, 0, Step::DeclareAttackers)
        .battlefield(0, mine)
        .battlefield(1, theirs);
    (0..seats).fold(scenario, |scenario, seat| scenario.life(seat, life))
}

/// The attack `engine` asks for.
fn options(engine: &Engine) -> AttackOptions {
    let Some(DecisionKind::DeclareAttackers(options)) = engine.decision().map(|d| &d.kind) else {
        panic!("no attack");
    };
    options.clone()
}

/// Whether `target` is a planeswalker or a battle.
fn permanent(target: &AttackTarget) -> bool {
    matches!(target, AttackTarget::Planeswalker(_))
}

/// How many of `attack` go at a permanent and how many at a player.
fn split(attack: &Attack) -> (usize, usize) {
    let permanents = attack.iter().filter(|(_, at)| permanent(at)).count();
    (permanents, attack.len() - permanents)
}

/// The policy without `rule`.
fn without(rule: Rule) -> Knobs {
    let mut knobs = Knobs::TUNED;
    knobs.without = f64::from(rule as u8);
    knobs
}

/// What a bot of `level` declares, which the engine takes.
fn declared(engine: &Engine, level: Level) -> Attack {
    let decision = engine.decision().unwrap().clone();
    let answer = brain(level, 11, pid(0), false).choose(&decision, Some(engine));
    apply_answer(&mut engine.clone(), &decision, answer.clone()).unwrap();
    match answer {
        Answer::DeclareAttackers(attack) => attack,
        other => panic!("{other:?}"),
    }
}

#[rstest]
fn the_fewest_creatures_take_a_planeswalker_out(
    #[values(2, 4)] seats: usize,
    #[values(1, 2, 3, 4, 5, 6)] loyalty: u32,
    #[values(1, 2, 3)] size: i32,
    #[values(1, 2, 4)] count: usize,
) {
    let theirs = vec![walker("Sarkhan the Masterless", loyalty)];
    let engine = table(seats, 40, bears("Ours", count, size), theirs)
        .build()
        .unwrap();
    let options = options(&engine);
    let seen = Seen::new(engine.state(), pid(0));
    let needed = (i32::try_from(loyalty).unwrap() + size - 1) / size;
    let needed = usize::try_from(needed).unwrap();
    let wanted = if needed <= count {
        (needed, count - needed)
    } else {
        (0, count)
    };
    assert_eq!(split(&quick_attack(&seen, &options)), wanted);
    assert_eq!(split(&safe_attack(&seen, &options)), wanted);
    // A search weighs an attack at the planeswalker and one at players alone too.
    let candidates = attack_candidates(&seen, &options);
    assert!(candidates.iter().any(|attack| split(attack).0 > 0));
    assert!(candidates.iter().any(|attack| split(attack) == (0, count)));
}

#[rstest]
fn every_level_attacks_a_planeswalker_nobody_guards(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[values(2, 4)] seats: usize,
    #[values("Sarkhan the Masterless", "Vivien Reid")] name: &str,
) {
    let engine = table(seats, 40, bears("Ours", 3, 2), vec![walker(name, 3)])
        .build()
        .unwrap();
    let (at_walker, _) = split(&declared(&engine, level));
    assert!(at_walker >= 2, "{at_walker} creatures at {name}");
    let old = with_knobs(without(Rule::Walkers), || declared(&engine, level));
    assert_eq!(split(&old).0, 0, "the rule does nothing here");
}

#[rstest]
// Alone against its controller the seat keeps all it gains.
#[case::duel(2, "Jace Beleren", 2)]
// With others at the table they gain as much, so a small one is not worth the damage and a big one still is.
#[case::pod(4, "Jace Beleren", 0)]
#[case::pod_big(4, "Sarkhan the Masterless", 2)]
fn a_planeswalker_is_worth_a_share_at_a_table_of_several(
    #[case] seats: usize,
    #[case] name: &str,
    #[case] wanted: usize,
) {
    let engine = table(seats, 40, bears("Ours", 3, 3), vec![walker(name, 4)])
        .build()
        .unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    let attack = quick_attack(&seen, &options(&engine));
    assert_eq!(split(&attack), (wanted, 3 - wanted));
}

#[rstest]
fn a_player_who_dies_comes_first(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[values(1, 3, 6)] life: i32,
    #[values(1, 3, 5)] loyalty: u32,
) {
    let theirs = vec![walker("Jace Beleren", loyalty)];
    let engine = table(2, life, bears("Ours", 3, 2), theirs).build().unwrap();
    let attack = declared(&engine, level);
    let at_player = i32::try_from(split(&attack).1).unwrap();
    assert!(2 * at_player >= life, "{attack:?}");
}

#[rstest]
fn blockers_that_eat_the_attackers_guard_a_planeswalker(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[values(1, 3)] loyalty: u32,
    #[values(2, 3)] count: usize,
    #[values(true, false)] untapped: bool,
) {
    let mut theirs: Vec<PresetPermanent> = bears("Wall", count, 5);
    if !untapped {
        for wall in &mut theirs {
            *wall = tapped(wall.card.clone());
        }
    }
    theirs.push(walker("Jace Beleren", loyalty));
    let engine = table(2, 40, bears("Ours", count, 2), theirs)
        .build()
        .unwrap();
    let attack = if untapped {
        declared(&engine, level)
    } else {
        // Tapped creatures guard nothing; how many stay home against them is another question.
        quick_attack(&Seen::new(engine.state(), pid(0)), &options(&engine))
    };
    assert_eq!(split(&attack).0 == 0, untapped, "{attack:?}");
}

#[rstest]
#[case::uses_itself_up("Davriel, Rogue Shadowmage", 1, 0)]
#[case::stays("Davriel, Rogue Shadowmage", 3, 1)]
#[case::adds_loyalty("Jace Beleren", 1, 1)]
fn a_planeswalker_on_its_last_use_is_left_alone(
    #[case] name: &str,
    #[case] loyalty: u32,
    #[case] wanted: usize,
) {
    let engine = table(2, 20, bears("Ours", 1, 4), vec![walker(name, loyalty)])
        .build()
        .unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    let attack = quick_attack(&seen, &options(&engine));
    assert_eq!(split(&attack), (wanted, 1 - wanted));
}

#[rstest]
fn creatures_one_opponent_holds_off_attack_the_open_planeswalker_of_another(
    #[values(1, 2)] loyalty: u32,
) {
    let engine = table(3, 40, bears("Ours", 2, 2), bears("Wall", 3, 5))
        .battlefield(2, [walker("Jace Beleren", loyalty)])
        .build()
        .unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    let attack = quick_attack(&seen, &options(&engine));
    assert_eq!(split(&attack).0, 1, "{attack:?}");
}

#[rstest]
fn an_attack_that_costs_mana_is_paid_or_not_made(
    #[values("Ghostly Prison", "Sphere of Safety")] tax: &str,
    #[values(0, 2, 4)] lands: usize,
    #[values(Level::Normal, Level::Hard)] level: Level,
) {
    let mut mine = bears("Ours", 3, 2);
    mine.extend((0..lands).map(|_| ready(forest())));
    let theirs = vec![walker("Jace Beleren", 3), ready(card(tax).unwrap())];
    let engine = table(2, 40, mine, theirs).build().unwrap();
    // The engine takes the declaration (`declared`), and it asks no more than the lands give.
    let attack = declared(&engine, level);
    let cost = options(&engine).cost_of(&attack);
    assert!(cost.mana_value() as usize <= lands, "{attack:?}");
}

#[rstest]
fn what_must_attack_does(
    #[values(1, 3, 5)] loyalty: u32,
    #[values(Level::Normal, Level::Hard)] level: Level,
) {
    let mut mine = bears("Ours", 1, 2);
    mine.push(ready(card("Alpine Guide").unwrap()));
    let engine = table(2, 40, mine, vec![walker("Jace Beleren", loyalty)])
        .build()
        .unwrap();
    let must = options(&engine).required;
    assert_eq!(must.len(), 1);
    let attack = declared(&engine, level);
    for id in must {
        assert!(attack.iter().any(|(sent, _)| *sent == id));
    }
}

#[rstest]
#[case::ours(0, 1, true)]
#[case::an_opponents(2, 1, false)]
fn a_battle_is_attacked_for_the_side_that_cast_it(
    #[case] controller: usize,
    #[case] protector: usize,
    #[case] wanted: bool,
) {
    let siege = with_counters(
        ready(card("Invasion of Eldraine").unwrap()),
        CounterKind::defense(),
        4,
    );
    let engine = table(3, 40, bears("Ours", 3, 2), Vec::new())
        .battlefield(controller, [protected_by(siege, protector)])
        .build()
        .unwrap();
    let options = options(&engine);
    let mut offered = options.attackers.iter().flat_map(|o| &o.defenders);
    assert!(offered.any(permanent), "the battle is no target");
    let seen = Seen::new(engine.state(), pid(0));
    let attack = quick_attack(&seen, &options);
    assert_eq!(split(&attack).0 > 0, wanted, "{attack:?}");
}

#[rstest]
// It lives through the block.
#[case::free(Level::Normal, 4, true)]
#[case::free_hard(Level::Hard, 4, true)]
// It dies, and is worth less than the planeswalker but more than three life of forty.
#[case::thrown_in_front(Level::Normal, 1, false)]
fn a_creature_blocks_for_its_planeswalker(
    #[case] level: Level,
    #[case] toughness: i32,
    #[case] for_the_player: bool,
    #[values(2, 3)] loyalty: u32,
    #[values(true, false)] at_walker: bool,
    #[values(true, false)] rule: bool,
) {
    let mut theirs = vec![ready(creature("Theirs", 2, &[], 1, toughness))];
    theirs.push(walker("Garruk Wildspeaker", loyalty));
    let engine = table(2, 40, bears("Ours", 1, 3), theirs).build().unwrap();
    let mut driver = Driver::new(engine).unwrap();
    let sent = options(driver.engine()).attackers[0].clone();
    let mut targets = sent.defenders.iter().copied();
    let target = targets.find(|t| permanent(t) == at_walker).unwrap();
    driver
        .answer(Answer::DeclareAttackers(vec![(sent.object, target)]))
        .unwrap();
    while !matches!(
        driver.decision().unwrap().kind,
        DecisionKind::DeclareBlockers(_)
    ) {
        driver.answer_passively().unwrap();
    }
    let decision = driver.decision().unwrap().clone();
    let knobs = if rule {
        Knobs::TUNED
    } else {
        without(Rule::Guards)
    };
    let answer = with_knobs(knobs, || {
        brain(level, 11, pid(1), false).choose(&decision, Some(driver.engine()))
    });
    let Answer::DeclareBlockers(blocks) = answer else {
        panic!("no blocks");
    };
    let wanted = if at_walker { rule } else { for_the_player };
    assert_eq!(!blocks.is_empty(), wanted);
}
