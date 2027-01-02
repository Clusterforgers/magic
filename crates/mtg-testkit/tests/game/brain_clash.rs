//! Goal: the attack weighed as a whole reads every pair as the engine's blocks do, is always a declaration the engine
//! takes, sends enough past few blockers and nobody into many, and each combat rule changes the positions it is for
//! while the ones beside them stay as they are.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::keyword::Keyword;
use mtg_engine::combat::{AttackTarget, blockers_needed, pair_may_block};
use mtg_engine::decision::{Answer, AttackOptions, DecisionKind};
use mtg_engine::rng::GameRng;
use mtg_engine::turn::Step;
use mtg_engine::{Engine, PresetPermanent};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::clash::better_attack;
use mtg_testkit::brain::combat::safe_attack;
use mtg_testkit::brain::knobs::{Knobs, Rule, with_knobs};
use mtg_testkit::brain::suite::{Theme, cases, run};
use mtg_testkit::brain::{HeuristicBot, Level, Seen, Settings, brain};
use mtg_testkit::cards::keyworded;
use mtg_testkit::driver::Driver;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// Creatures of random size, each with one of the keywords that say who blocks whom or none.
fn board(rng: &mut GameRng, side: usize, most: u64) -> Vec<PresetPermanent> {
    let keywords: [&[Keyword]; 8] = [
        &[],
        &[],
        &[Keyword::Flying],
        &[Keyword::Reach],
        &[Keyword::Menace],
        &[Keyword::Fear],
        &[Keyword::Shadow],
        &[Keyword::Skulk],
    ];
    (0..=rng.below(most))
        .map(|at| {
            let (power, toughness) = (1 + rng.below(5), 1 + rng.below(5));
            ready(keyworded(
                &format!("Beast {side}.{at}"),
                i32::try_from(power).unwrap(),
                i32::try_from(toughness).unwrap(),
                keywords[usize::try_from(rng.below(8)).unwrap()],
            ))
        })
        .collect()
}

/// A random table of `seats` where seat 0 declares attackers.
fn random_table(seats: usize, seed: u64) -> Engine {
    let mut rng = GameRng::substream(seed, 0xC1A5);
    let mut scenario = Scenario::new(seats).at(6, 0, Step::DeclareAttackers);
    for seat in 0..seats {
        let life = i32::try_from(3 + rng.below(20)).unwrap();
        scenario = scenario
            .battlefield(seat, board(&mut rng, seat, 5))
            .life(seat, life);
    }
    scenario.build().unwrap()
}

fn offered(engine: &Engine) -> AttackOptions {
    match engine.decision().map(|d| &d.kind) {
        Some(DecisionKind::DeclareAttackers(options)) => options.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_pair_is_read_as_the_blocks_are_offered() {
    let mut pairs = 0;
    for seed in 0..150 {
        let engine = random_table(2, seed);
        let attack: Vec<_> = offered(&engine)
            .attackers
            .iter()
            .map(|option| (option.object, AttackTarget::Player(pid(1))))
            .collect();
        let walls: Vec<_> = Seen::new(engine.state(), pid(1))
            .bodies()
            .into_iter()
            .filter(|body| body.controller == pid(1))
            .collect();
        let foretold: Vec<_> = attack
            .iter()
            .flat_map(|(sent, _)| walls.iter().map(move |wall| (wall.id, *sent)))
            .filter(|(wall, sent)| {
                let able = walls
                    .iter()
                    .filter(|w| pair_may_block(engine.state(), *sent, w.id))
                    .count();
                pair_may_block(engine.state(), *sent, *wall)
                    && able >= blockers_needed(engine.state(), *sent)
            })
            .collect();
        let mut driver = Driver::new(engine).unwrap();
        driver
            .answer(Answer::DeclareAttackers(attack.clone()))
            .unwrap();
        let mut offers = Vec::new();
        for _ in 0..10 {
            let Ok(decision) = driver.decision().cloned() else {
                break;
            };
            if let DecisionKind::DeclareBlockers(options) = &decision.kind {
                for option in &options.blockers {
                    offers.extend(option.can_block.iter().map(|sent| (option.object, *sent)));
                }
                break;
            }
            driver.answer(Driver::passive_answer(&decision)).unwrap();
        }
        // An attacker that needs two is offered to each that may be one of them, whether or not a second is there.
        offers.retain(|(_, sent)| {
            let able = walls
                .iter()
                .filter(|w| pair_may_block(driver.engine().state(), *sent, w.id))
                .count();
            able >= blockers_needed(driver.engine().state(), *sent)
        });
        let (mut foretold, mut offers) = (foretold, offers);
        foretold.sort_unstable();
        offers.sort_unstable();
        assert_eq!(foretold, offers, "seed {seed}");
        pairs += offers.len();
    }
    assert!(pairs > 200, "{pairs} pairs");
}

#[rstest]
#[case::duel(2)]
#[case::three(3)]
#[case::four(4)]
fn the_engine_takes_the_attack_weighed(#[case] seats: usize) {
    let mut other = 0;
    for seed in 0..150 {
        let engine = random_table(seats, seed);
        let options = offered(&engine);
        let seen = Seen::new(engine.state(), pid(0));
        let held = safe_attack(&seen, &options);
        let attack = better_attack(&seen, &options, held.clone(), &[]);
        other += usize::from(attack != held);
        let decision = engine.decision().unwrap().clone();
        let answer = Answer::DeclareAttackers(attack);
        apply_answer(&mut engine.clone(), &decision, answer)
            .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
    }
    assert!(other > 10, "{other} attacks changed");
}

#[rstest]
#[case::five_past_one(5, 1, true)]
#[case::eight_past_two(8, 2, true)]
#[case::one_into_one(1, 1, false)]
#[case::two_into_two(2, 2, false)]
#[case::three_into_four(3, 4, false)]
fn numbers_decide_whether_a_swarm_goes(
    #[case] raiders: usize,
    #[case] giants: usize,
    #[case] goes: bool,
    #[values(2, 3)] power: i32,
) {
    let many = |n: usize, name: &str, size: i32| -> Vec<PresetPermanent> {
        (0..n)
            .map(|_| ready(keyworded(name, size, size, &[])))
            .collect()
    };
    let engine = Scenario::new(2)
        .at(6, 0, Step::DeclareAttackers)
        .battlefield(0, many(raiders, "Raider", power))
        .battlefield(1, many(giants, "Giant", power + 1))
        .build()
        .unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    let attack = better_attack(&seen, &offered(&engine), Vec::new(), &[]);
    assert_eq!(!attack.is_empty(), goes, "{attack:?}");
}

/// The combat positions Normal passes with the rules `knobs` leaves on, its fights compared among several opponents or
/// read off the table alone.
fn passed(knobs: &Knobs, melee: bool) -> Vec<&'static str> {
    let settings = Settings {
        melee,
        ..Settings::NORMAL.untimed()
    };
    with_knobs(*knobs, || {
        cases()
            .into_iter()
            .filter(|case| case.theme == Theme::Combat)
            .filter(|case| {
                let mut bot = HeuristicBot::new(1, pid(0), settings);
                run(case, &mut bot).unwrap().passed
            })
            .map(|case| case.name)
            .collect()
    })
}

/// Each rule alone on top of those before 80, and what it mends.
#[rstest]
#[case::whole_attack(80.0, &["swarm_past_the_lone_giant", "no_attack_into_a_double_block", "kill_two_players_at_once",
    "a_crowded_table_does_not_hold_the_flyer", "the_forced_attacker_goes_where_it_lives", "deal_the_tenth_poison",
    "finish_with_the_commander"])]
#[case::other_deaths(81.0, &["block_the_tenth_poison", "chump_the_twenty_first_damage"])]
#[case::three_blockers(82.0, &["three_blocks_kill_the_colossus"])]
#[case::regrowth(83.0, &["skeletons_block_and_regenerate"])]
#[case::openers(84.0, &["tap_the_blocker_first"])]
#[case::evasion(85.0, &["send_the_unblockable", "protection_walks_past", "menace_past_the_lone_giant",
    "first_strike_attacks_the_small"])]
fn a_rule_mends_its_positions_and_breaks_none(#[case] rule: f64, #[case] mended: &[&str]) {
    // The model of who wins finds some of these aims without the rule.
    let mut knobs = Knobs {
        winner_aim: 0.0,
        ..Knobs::TUNED
    };
    knobs.sense = 79.0;
    let before = passed(&knobs, false);
    knobs.sense = Knobs::TUNED.sense;
    knobs.only = rule;
    let after = passed(&knobs, false);
    for name in mended {
        assert!(!before.contains(name), "{name} passes without the rule");
        assert!(after.contains(name), "{name} fails with it");
    }
    for name in &before {
        assert!(after.contains(name), "{name} is lost");
    }
    // The comparison counts the next attack of each of the three opponents in full and keeps the flyer home.
    let shipped = passed(&Knobs::TUNED, true);
    for name in mended {
        if *name == "a_crowded_table_does_not_hold_the_flyer" {
            continue;
        }
        assert!(shipped.contains(name), "{name} fails as Normal plays");
    }
}

#[rstest]
fn damage_past_every_count_is_still_blocked(
    #[values(1, 2, 3)] raiders: usize,
    #[values(100, 1_000_000, i32::MAX)] power: i32,
) {
    let side = |name: &str, n: usize, power: i32| -> Vec<PresetPermanent> {
        (0..n)
            .map(|_| ready(keyworded(name, power, 1, &[])))
            .collect()
    };
    let scenario = Scenario::new(2)
        .at(6, 1, Step::DeclareAttackers)
        .battlefield(0, side("Guard", raiders, 1))
        .battlefield(1, side("Raider", raiders, power));
    let mut driver = Driver::from_scenario(scenario).unwrap();
    let attack = offered(driver.engine())
        .attackers
        .iter()
        .map(|option| (option.object, AttackTarget::Player(pid(0))))
        .collect();
    driver.answer(Answer::DeclareAttackers(attack)).unwrap();
    for _ in 0..10 {
        let decision = driver.decision().unwrap().clone();
        if matches!(decision.kind, DecisionKind::DeclareBlockers(_)) {
            let mut bot = brain(Level::Normal, 1, pid(0), false);
            let answer = bot.choose(&decision, Some(driver.engine()));
            assert!(matches!(&answer, Answer::DeclareBlockers(blocks) if blocks.len() == raiders));
            return;
        }
        driver.answer(Driver::passive_answer(&decision)).unwrap();
    }
    panic!("no block was asked for");
}

/// Whether Normal blocks every one of `n` attackers, each of whom kills.
fn meets_all(n: usize, knobs: &Knobs) -> bool {
    let side = |name: &str, power: i32| -> Vec<PresetPermanent> {
        (0..n)
            .map(|_| ready(keyworded(name, power, 3, &[])))
            .collect()
    };
    let scenario = Scenario::new(2)
        .at(6, 1, Step::DeclareAttackers)
        .battlefield(0, side("Guard", 1))
        .battlefield(1, side("Raider", 4))
        .life(0, 3);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    let attack = offered(driver.engine())
        .attackers
        .iter()
        .map(|option| (option.object, AttackTarget::Player(pid(0))))
        .collect();
    driver.answer(Answer::DeclareAttackers(attack)).unwrap();
    for _ in 0..10 {
        let decision = driver.decision().unwrap().clone();
        if matches!(decision.kind, DecisionKind::DeclareBlockers(_)) {
            let mut bot = brain(Level::Normal, 1, pid(0), false);
            let answer = with_knobs(*knobs, || bot.choose(&decision, Some(driver.engine())));
            let Answer::DeclareBlockers(blocks) = answer else {
                panic!("{answer:?}");
            };
            let met: std::collections::BTreeSet<_> = blocks.iter().map(|(_, sent)| *sent).collect();
            return met.len() == n;
        }
        driver.answer(Driver::passive_answer(&decision)).unwrap();
    }
    panic!("no block was asked for");
}

#[rstest]
fn a_wide_attack_is_met_when_every_block_is_needed(#[values(2, 5, 7)] n: usize) {
    assert!(meets_all(n, &Knobs::TUNED));
}

#[test]
fn the_budget_alone_does_not_meet_a_wide_attack() {
    let mut knobs = Knobs::TUNED;
    // Without rule 86, and without the arithmetic that needs no budget.
    knobs.sense = 72.0;
    assert!(!meets_all(7, &knobs));
}

/// The creatures of `sizes`: a power and a toughness, with `t` for trample, `f` for flying and `r` for reach.
fn army(name: &str, sizes: &str) -> Vec<PresetPermanent> {
    let of = |(at, text): (usize, &str)| {
        let (size, marks) = text.split_at(3);
        let number = |at: usize| i32::from(size.as_bytes()[at] - b'0');
        let keywords: Vec<Keyword> = marks
            .chars()
            .map(|mark| match mark {
                't' => Keyword::Trample,
                'f' => Keyword::Flying,
                _ => Keyword::Reach,
            })
            .collect();
        ready(keyworded(
            &format!("{name} {at}"),
            number(0),
            number(2),
            &keywords,
        ))
    };
    sizes.split(' ').enumerate().map(of).collect()
}

/// A whole side sent at a player who can live by blocking and kills with what is left untapped: with rule 151 the
/// defenders do so, and most stay at home; without it the model stops at the blocks that pay for themselves and reads a
/// kill. Where nobody can hold enough, half the side or more goes either way.
#[rstest]
#[case::the_trampler_is_held_by_the_toughest(
    "8/4tf 5/5t 5/5t 3/3t 3/2 3/2 3/2 2/1 2/1 2/1 2/2 2/4r 1/1 1/1",
    "5/5t 5/5t 4/1 3/3t 3/3t 3/3 3/3 3/3 3/2 2/4r 2/2 2/2 1/1 1/1 1/1",
    12,
    true
)]
#[case::too_few_to_live("3/3 3/3 3/3 3/3 3/3 3/3", "1/1 1/1", 6, false)]
fn who_can_live_by_blocking_does(
    #[case] mine: &str,
    #[case] theirs: &str,
    #[case] life: i32,
    #[case] lives: bool,
    #[values(true, false)] rule: bool,
) {
    let engine = Scenario::new(2)
        .at(9, 0, Step::DeclareAttackers)
        .battlefield(0, army("Mine", mine))
        .battlefield(1, army("Theirs", theirs))
        .life(0, 20)
        .life(1, life)
        .build()
        .unwrap();
    let options = offered(&engine);
    let seen = Seen::new(engine.state(), pid(0));
    let attack = with_knobs(Knobs::playing(Rule::Chumps, rule), || {
        better_attack(&seen, &options, options.legal_attack(), &[])
    });
    let all_out = 2 * attack.len() >= options.attackers.len();
    assert_eq!(all_out, !(rule && lives), "{attack:?}");
}
