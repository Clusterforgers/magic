//! Goal: a Hard or Very Hard bot with an opponent in reach makes a play that changes nothing (Crypt Rats at X = 0 with every land tapped) no more often than the turn's repeat cap and then goes on to the attack that wins, the endgame search skips plays held for the turn, the cap still lets the bot repeat plays that change the game (a firebreathing pump with real mana for lethal), and an Equipment that lies on a creature is moved once in a step.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::mana::ManaCost;
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::endgame::forced_win;
use mtg_testkit::brain::{Level, brain, paced_brain};
use mtg_testkit::cards::{free_creature, mountain, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::{Scenario, ready, tapped};
use rstest::rstest;

use crate::common::pid;

/// The turn of the table.
const TURN: u32 = 13;

/// Answers a test plays of one turn: far more than the plays and the attack need, far fewer than the watchdog's cap.
const ANSWERS: usize = 600;

/// Most times a brain may make one play in a turn (`REPEATS` of the brain).
const REPEATS: usize = 3;

/// The boss's seat.
const BOSS: usize = 1;

/// Seat 1 holds Crypt Rats with every land tapped (so X is 0 and the ability changes nothing) and seven 1/1 bodies;
/// seat 0 holds a 6/6 blocker at `life`.
fn crypt_table(life: i32) -> Engine {
    let rats = card("Crypt Rats").unwrap();
    let mut boss = vec![ready(rats)];
    boss.extend((0..4).map(|_| tapped(swamp())));
    boss.extend((0..7).map(|at| ready(free_creature(&format!("Rat {at}"), 1, 1))));
    Scenario::new(2)
        .at(TURN, BOSS, Step::Main1)
        .battlefield(BOSS, boss)
        .battlefield(0, vec![ready(free_creature("Tyrant", 6, 6))])
        .life(0, life)
        .build()
        .unwrap()
}

/// A creature costing nothing, 1/1, with a `{R}` pump of +1/+0 until end of turn.
fn firebreather() -> Arc<CardDefinition> {
    let pump: Ability = serde_json::from_str(
        r#"{"Activated":{"cost":"{R}","effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}"#,
    )
    .unwrap();
    Arc::new(
        CardDefinition::new("Firebreather")
            .with_type(CardType::Creature)
            .with_mana_cost(ManaCost::parse("{0}").unwrap())
            .with_power_toughness(1, 1)
            .with_rules(pump),
    )
}

/// Plays the turn of `table` with a brain of `level` for the boss and a Normal brain for the other seat; returns how
/// many activations the boss made and the table after.
fn play_turn(mut table: Engine, level: Level) -> (usize, Engine) {
    let mut boss = brain(level, 5, pid(BOSS), false);
    let mut hero = brain(Level::Normal, 5, pid(0), false);
    let mut activations = 0;
    for _ in 0..ANSWERS {
        let Some(decision) = table.decision().cloned() else {
            break;
        };
        if table.state().turn().number() != TURN {
            break;
        }
        let answer = if decision.player == pid(BOSS) {
            boss.choose(&decision, Some(&table))
        } else {
            hero.choose(&decision, Some(&table))
        };
        if decision.player == pid(BOSS)
            && matches!(answer, Answer::Priority(PriorityAction::Activate(_)))
        {
            activations += 1;
        }
        apply_answer(&mut table, &decision, answer).unwrap();
    }
    (activations, table)
}

#[rstest]
fn a_play_that_changes_nothing_is_made_at_most_the_repeat_cap_and_the_attack_follows(
    #[values(Level::Hard, Level::VeryHard)] level: Level,
    #[values(4, 40)] life: i32,
) {
    let (activations, table) = play_turn(crypt_table(life), level);
    assert!(activations <= REPEATS, "{activations} activations");
    if life == 4 {
        // Six attackers past one blocker are lethal: the turn ends in the win, not in the answer limit.
        assert!(table.result().is_some(), "the game goes on");
    } else {
        assert!(table.state().turn().number() > TURN, "the turn goes on");
    }
}

#[test]
fn the_endgame_search_skips_plays_held_for_the_turn() {
    let table = crypt_table(4);
    let decision = table.decision().cloned().unwrap();
    let DecisionKind::Priority(options) = &decision.kind else {
        panic!("not priority");
    };
    let play = PriorityAction::Activate(options.abilities[0]);
    // The activation "wins" because the quick policies attack for lethal whatever it did, so it is the first answer.
    let first = forced_win(&table, pid(BOSS), &decision, 5, None, &[]);
    assert_eq!(first, Some(Answer::Priority(play.clone())));
    let held = forced_win(&table, pid(BOSS), &decision, 5, None, &[play]);
    assert_ne!(held, first);
}

#[rstest]
fn repeated_pumps_with_real_mana_for_lethal_still_happen(
    #[values(Level::Hard, Level::VeryHard)] level: Level,
) {
    let mut boss = vec![ready(firebreather())];
    boss.extend((0..3).map(|_| ready(mountain())));
    let table = Scenario::new(2)
        .at(TURN, BOSS, Step::Main1)
        .battlefield(BOSS, boss)
        .life(0, 4)
        .build()
        .unwrap();
    let (activations, table) = play_turn(table, level);
    assert!(table.result().is_some(), "the game goes on");
    assert_eq!(activations, 3, "three pumps make the lethal 4");
}

/// Seat 1 has `name`, six lands and `bodies` in its first main phase.
fn armoury(name: &str, bodies: &[(i32, i32)]) -> Engine {
    let mut boss = vec![ready(card(name).unwrap())];
    boss.extend((0..6).map(|_| ready(mountain())));
    boss.extend(bodies.iter().enumerate().map(|(at, (power, toughness))| {
        ready(free_creature(&format!("Body {at}"), *power, *toughness))
    }));
    Scenario::new(2)
        .at(TURN, BOSS, Step::Main1)
        .battlefield(BOSS, boss)
        .battlefield(0, vec![ready(free_creature("Tyrant", 6, 6))])
        .library(BOSS, (0..20).map(|_| mountain()))
        .build()
        .unwrap()
}

#[rstest]
fn an_equipment_on_a_creature_is_moved_once_in_a_step(
    #[values(Level::Normal, Level::Hard, Level::VeryHard)] level: Level,
    #[values("Swiftfoot Boots", "Skullclamp", "Bonesplitter")] name: &str,
    #[values(1, 2, 3, 4)] seed: u64,
) {
    let table = armoury(name, &[(3, 3), (2, 4), (4, 4)]);
    let moves = moves(table, level, seed);
    let steps: Vec<_> = moves.iter().collect();
    assert!(steps.windows(2).all(|two| two[0] != two[1]), "{moves:?}");
}

/// The steps in which the seat of the armoury activated an ability this turn.
fn moves(mut table: Engine, level: Level, seed: u64) -> Vec<Step> {
    let mut brains = [0, 1].map(|seat| paced_brain(level, seed, pid(seat)));
    let mut moves = Vec::new();
    while let Some(decision) = table.decision().cloned() {
        if table.state().turn().number() != TURN {
            break;
        }
        let old = std::env::var("SENSE")
            .ok()
            .map(|s| s.parse::<f64>().unwrap());
        let knobs = mtg_testkit::brain::knobs::Knobs {
            sense: old.unwrap_or(99.0),
            ..mtg_testkit::brain::knobs::Knobs::default()
        };
        let answer = mtg_testkit::brain::knobs::with_knobs(knobs, || {
            brains[decision.player.index()].choose(&decision, Some(&table))
        });
        if matches!(answer, Answer::Priority(PriorityAction::Activate(_))) {
            moves.push(table.state().turn().step());
        }
        apply_answer(&mut table, &decision, answer).unwrap();
    }
    moves
}

/// A Skullclamp that kills what it is put on is put on the next one.
#[rstest]
fn an_equipment_that_fell_off_is_put_on_again(#[values(1, 2, 3)] seed: u64) {
    let table = armoury("Skullclamp", &[(1, 1), (1, 1), (1, 1), (1, 1)]);
    let moves = moves(table, Level::Normal, seed);
    assert!(moves.len() > 1, "{moves:?}");
}
