//! Goal: the common-sense rules of the bots hold over hundreds of generated boards (no attack that wastes a kill or
//! throws creatures away, no block that loses a game another block saves, equal luck for every play compared, types
//! read off the seat's own cards, no hand of lands alone), where the policy without them slips; and the detectors name
//! a bad play and stay silent on the good one beside it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use mtg_cards::keyword::Keyword;
use mtg_engine::choose::{NumberChoice, Target, TargetChoice};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, MulliganChoice, MulliganOptions, PriorityAction};
use mtg_engine::rng::GameRng;
use mtg_engine::turn::Step;
use mtg_engine::{Engine, PresetPermanent};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::choices::keep;
use mtg_testkit::brain::combat::{sure_damage, sure_kill};
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::{Horizon, Level, Search, Seen, Settings, brain};
use mtg_testkit::cards::{creature, forest, island, keyworded, mountain, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::scenario::tapped;
use mtg_testkit::sense::{Slip, Watch};
use mtg_testkit::{Scenario, fuzz_setup, ready};
use rstest::rstest;

use crate::common::pid;

/// Up to `most` creatures of random size and keywords, some of them tapped.
fn board(rng: &mut GameRng, side: usize, most: u64) -> Vec<PresetPermanent> {
    let keywords: [&[Keyword]; 5] = [
        &[],
        &[],
        &[Keyword::Flying],
        &[Keyword::Deathtouch],
        &[Keyword::Vigilance],
    ];
    (0..rng.below(most + 1))
        .map(|at| {
            let (power, toughness) = (rng.below(6), 1 + rng.below(6));
            let made = keyworded(
                &format!("Beast {side}.{at}"),
                i32::try_from(power).unwrap(),
                i32::try_from(toughness).unwrap(),
                keywords[usize::try_from(rng.below(5)).unwrap()],
            );
            if side > 0 && rng.below(3) == 0 {
                tapped(made)
            } else {
                ready(made)
            }
        })
        .collect()
}

/// A random table of `seats` with seat 0 to attack, or with seat 1 attacking and seat 0 to block.
fn random_table(seats: usize, seed: u64) -> Scenario {
    let mut rng = GameRng::substream(seed, 0x5E_45E);
    let mut scenario = Scenario::new(seats);
    for seat in 0..seats {
        let life = i32::try_from(3 + rng.below(20)).unwrap();
        scenario = scenario
            .battlefield(seat, board(&mut rng, seat, 5))
            .life(seat, life);
    }
    scenario
}

/// The slips a detector reads in `answer` to the pending decision.
fn read(engine: &Engine, answer: &Answer) -> Vec<Slip> {
    let mut watch = Watch::default();
    watch.answered(engine, engine.decision().unwrap(), answer);
    watch.findings().iter().map(|found| found.slip).collect()
}

/// The slips of Normal's answers over `tables`, with the common-sense rules up to `sense`.
fn slips_of(tables: &[Engine], sense: f64) -> BTreeMap<Slip, usize> {
    let mut knobs = Knobs::TUNED;
    knobs.sense = sense;
    with_knobs(knobs, || {
        let mut counts = BTreeMap::new();
        for engine in tables {
            let mut bot = brain(Level::Normal, 7, pid(0), false);
            let answer = bot.choose(engine.decision().unwrap(), Some(engine));
            for slip in read(engine, &answer) {
                *counts.entry(slip).or_default() += 1;
            }
        }
        counts
    })
}

#[rstest]
#[case::duel(2)]
#[case::three(3)]
#[case::four(4)]
fn no_attack_misses_a_kill_or_throws_creatures_away(#[case] seats: usize) {
    let tables: Vec<Engine> = (0..200)
        .map(|seed| {
            random_table(seats, seed)
                .at(6, 0, Step::DeclareAttackers)
                .build()
                .unwrap()
        })
        .filter(|engine| {
            matches!(engine.decision().map(|d| &d.kind), Some(DecisionKind::DeclareAttackers(o)) if !o.attackers.is_empty())
        })
        .collect();
    assert!(tables.len() > 100, "{} tables", tables.len());
    let plain = slips_of(&tables, 0.0);
    let now = slips_of(&tables, 99.0);
    let kill = if seats == 2 {
        Slip::MissesWinningAttack
    } else {
        Slip::MissesKill
    };
    assert!(plain.get(&kill).copied().unwrap_or(0) > 0, "{plain:?}");
    for slip in [Slip::MissesWinningAttack, Slip::ChumpAttack] {
        assert_eq!(now.get(&slip), None, "{now:?}");
    }
    // Spreading the attack over the table loses games, so an open player may be spared, though less often.
    let spares =
        |counts: &BTreeMap<Slip, usize>| counts.get(&Slip::SparesOpenPlayer).copied().unwrap_or(0);
    assert!(spares(&now) <= spares(&plain), "{now:?} against {plain:?}");
    // A kill that leaves the seat dead to the others' next attacks may be left alone, no other.
    let (free, risky): (Vec<Engine>, Vec<Engine>) = tables.into_iter().partition(|engine| {
        let Some(DecisionKind::DeclareAttackers(options)) = engine.decision().map(|d| &d.kind)
        else {
            return false;
        };
        sure_kill(&Seen::new(engine.state(), pid(0)), options).is_some()
    });
    let missed = |tables: &[Engine], sense| slips_of(tables, sense).get(&kill).copied();
    assert!(missed(&free, 0.0) > Some(0), "no kill is free");
    assert_eq!(missed(&free, 99.0), None);
    assert_eq!(missed(&free, Knobs::TUNED.sense), None);
    assert!(missed(&risky, 99.0) <= missed(&risky, 0.0));
}

#[test]
fn no_block_loses_a_game_another_block_saves() {
    let mut tables = Vec::new();
    for seed in 0..300 {
        // Several attackers, each worth a block, and too little life to let more than one or two through.
        let mut rng = GameRng::substream(seed, 0xB10C);
        let mut side = |name: &str, most: u64| -> Vec<PresetPermanent> {
            (0..2 + rng.below(most))
                .map(|at| {
                    let (power, toughness) = (1 + rng.below(5), 1 + rng.below(5));
                    ready(keyworded(
                        &format!("{name} {at}"),
                        i32::try_from(power).unwrap(),
                        i32::try_from(toughness).unwrap(),
                        &[],
                    ))
                })
                .collect()
        };
        let scenario = Scenario::new(2)
            .at(6, 1, Step::DeclareAttackers)
            .battlefield(0, side("Guard", 4))
            .battlefield(1, side("Raider", 4))
            .life(0, i32::try_from(2 + seed % 6).unwrap());
        let mut driver = Driver::from_scenario(scenario).unwrap();
        let decision = driver.decision().unwrap().clone();
        let DecisionKind::DeclareAttackers(options) = &decision.kind else {
            continue;
        };
        let attack = options
            .attackers
            .iter()
            .map(|option| (option.object, AttackTarget::Player(pid(0))))
            .collect();
        driver.answer(Answer::DeclareAttackers(attack)).unwrap();
        for _ in 0..10 {
            let Ok(decision) = driver.decision().cloned() else {
                break;
            };
            if matches!(decision.kind, DecisionKind::DeclareBlockers(_)) {
                tables.push(driver.engine().clone());
                break;
            }
            driver.answer(Driver::passive_answer(&decision)).unwrap();
        }
    }
    assert!(tables.len() > 100, "{} tables", tables.len());
    let plain = slips_of(&tables, 0.0);
    assert!(
        plain.get(&Slip::DiesUnblocked).copied().unwrap_or(0) > 0,
        "{plain:?}"
    );
    let now = slips_of(&tables, 99.0);
    for slip in [
        Slip::DiesUnblocked,
        Slip::CommanderChump,
        Slip::PointlessChump,
    ] {
        assert_eq!(now.get(&slip), None, "{now:?}");
    }
}

/// The scores ten simulations of the same cast give, under the rules up to `sense`.
fn scores(engine: &Engine, sense: f64) -> Vec<f64> {
    let mut knobs = Knobs::TUNED;
    knobs.sense = sense;
    with_knobs(knobs, || {
        let Some(DecisionKind::Priority(options)) = engine.decision().map(|d| &d.kind) else {
            panic!("no priority");
        };
        let play = Answer::Priority(PriorityAction::CastSpell(options.castable[0]));
        let mut search = Search::new(pid(0), Settings::NORMAL, 7);
        (0..10)
            .map(|_| {
                search
                    .outcome(engine, play.clone(), Horizon::Settle)
                    .unwrap()
                    .score
            })
            .collect()
    })
}

#[rstest]
fn the_same_play_meets_the_same_luck(
    #[values("Consuming Vapors", "Clip Wings")] edict: &str,
    #[values(2, 4, 6)] creatures: i32,
) {
    // What the opponent gives up is their choice, which a simulation leaves to luck.
    let theirs = (1..=creatures).map(|size| {
        ready(keyworded(
            &format!("Bird {size}"),
            size,
            size,
            &[Keyword::Flying],
        ))
    });
    let engine = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .hand(0, [card(edict).unwrap()])
        .battlefield(0, (0..4).flat_map(|_| [ready(swamp()), ready(forest())]))
        .battlefield(1, theirs)
        .build()
        .unwrap();
    let differ = |scores: &[f64]| scores.iter().any(|score| (score - scores[0]).abs() > 1e-9);
    assert!(differ(&scores(&engine, 0.0)), "luck decides nothing here");
    assert!(!differ(&scores(&engine, 99.0)));
}

#[rstest]
fn a_hand_of_one_land_or_lands_alone_goes_back(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] lands: usize,
    #[values(0, 1, 2, 3)] taken: u32,
) {
    let hand = (0..7).map(|at| {
        if at < lands {
            mountain()
        } else {
            creature(&format!("Bear {at}"), 1, &[], 2, 2)
        }
    });
    let engine = Scenario::new(2)
        .at(1, 0, Step::Main1)
        .hand(0, hand)
        .build()
        .unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    let options = MulliganOptions {
        hand: seen.own_hand().to_vec(),
        mulligans_taken: taken,
        can_mulligan: true,
        free_mulligans: 1,
        bottom_if_keep: taken.saturating_sub(1) as usize,
        bottom_if_mulligan: taken as usize,
        hand_if_mulligan: None,
        scry_if_keep: None,
        scry_if_mulligan: None,
        r115_powders: Vec::new(),
    };
    let kept = keep(&seen, &options);
    let hopeless = lands <= 1 || lands == 7;
    if hopeless && taken <= 2 {
        assert!(!kept);
    }
    // With five cards left, or a hand that plays, the third is kept.
    if taken == 3 || (taken == 2 && !hopeless) {
        assert!(kept);
    }
}

#[rstest]
#[case::no_land_in_the_deck(0)]
#[case::one_land_in_twenty(5)]
#[case::a_deck_that_plays(40)]
#[case::lands_alone(100)]
fn a_seat_takes_at_most_four_new_hands_however_many_are_free(
    #[case] lands: usize,
    #[values(1, 2, 3, 4, 5, 6)] seed: u64,
) {
    let mut setup = fuzz_setup(2, seed);
    setup.house_rules.free_mulligans = Some(100);
    for seat in &mut setup.players {
        seat.library = (0..100)
            .map(|at| {
                if at < lands {
                    mountain()
                } else {
                    creature(&format!("Bear {at}"), 1, &[], 2, 2)
                }
            })
            .collect();
    }
    let mut engine = Engine::new(setup).unwrap();
    let mut taken = [0; 2];
    while let Some(decision) = engine.decision().cloned() {
        let DecisionKind::Mulligan(options) = &decision.kind else {
            break;
        };
        assert_eq!((options.hand.len(), options.bottom_if_keep), (7, 0));
        let seen = Seen::new(engine.state(), decision.player);
        let kept = keep(&seen, options);
        taken[decision.player.index()] += u32::from(!kept);
        let choice = if kept {
            MulliganChoice::Keep
        } else {
            MulliganChoice::Mulligan
        };
        engine
            .apply_for(decision.player, Answer::Mulligan(choice))
            .unwrap();
    }
    assert!(taken.iter().all(|taken| *taken <= 4), "{taken:?}");
    if lands == 0 || lands == 100 {
        assert_eq!(taken, [4, 4], "no hand of such a deck is a good one");
    }
}

#[rstest]
#[case::elves("Llanowar Elves", 14)]
#[case::bears("Grizzly Bears", 11)]
#[case::visionary("Elvish Visionary", 14)]
fn a_chosen_creature_type_is_one_of_the_seats_own(#[case] ours: &str, #[case] life: i32) {
    let engine = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .hand(0, [card("Adaptive Automaton").unwrap()])
        .battlefield(
            0,
            (0..3)
                .flat_map(|_| [ready(mountain()), ready(card(ours).unwrap())])
                .collect::<Vec<_>>(),
        )
        .battlefield(1, (0..3).map(|_| ready(swamp())))
        .life(1, 20)
        .build()
        .unwrap();
    let mut driver = Driver::new(engine).unwrap();
    let mut bot = brain(Level::Normal, 7, pid(0), false);
    while driver.engine().state().turn().step() != Step::Main2 {
        let decision = driver.decision().unwrap().clone();
        let answer = if decision.player == pid(0) {
            bot.choose(&decision, Some(driver.engine()))
        } else {
            Driver::passive_answer(&decision)
        };
        driver.answer(answer).unwrap();
    }
    assert_eq!(driver.engine().state().player(pid(1)).unwrap().life(), life);
}

/// A table where seat 0 has to act, a play its detector names, and one it does not.
struct Pair {
    engine: Engine,
    bad: Answer,
    good: Answer,
    slip: Slip,
}

/// Seat 0 attacks with two 3/3 against `theirs`, seat 1 at `life`.
fn attack_pair(theirs: Vec<PresetPermanent>, life: i32, all: bool, slip: Slip) -> Pair {
    let engine = Scenario::new(2)
        .at(5, 0, Step::DeclareAttackers)
        .battlefield(
            0,
            [
                ready(creature("A", 1, &[], 3, 3)),
                ready(creature("B", 1, &[], 3, 3)),
            ],
        )
        .battlefield(1, theirs)
        .life(1, life)
        .build()
        .unwrap();
    let Some(DecisionKind::DeclareAttackers(options)) = engine.decision().map(|d| d.kind.clone())
    else {
        panic!("no attack");
    };
    let everyone = Answer::DeclareAttackers(
        options
            .attackers
            .iter()
            .map(|option| (option.object, AttackTarget::Player(pid(1))))
            .collect(),
    );
    let nobody = Answer::DeclareAttackers(Vec::new());
    let (bad, good) = if all {
        (everyone, nobody)
    } else {
        (nobody, everyone)
    };
    Pair {
        engine,
        bad,
        good,
        slip,
    }
}

#[rstest]
#[case::win_missed(attack_pair(vec![], 6, false, Slip::MissesWinningAttack))]
#[case::win_missed_past_one_blocker(attack_pair(vec![ready(creature("Wall", 1, &[], 0, 9))], 3, false, Slip::MissesWinningAttack))]
#[case::win_missed_past_the_tapped(attack_pair(vec![tapped(creature("Wall", 1, &[], 9, 9))], 6, false, Slip::MissesWinningAttack))]
#[case::open_player_spared(attack_pair(vec![], 20, false, Slip::SparesOpenPlayer))]
#[case::chump_attack(attack_pair(vec![ready(creature("Big", 1, &[], 5, 5)), ready(creature("Bigger", 1, &[], 6, 6))], 20, true, Slip::ChumpAttack))]
fn a_detector_names_the_bad_attack_and_not_the_good_one(#[case] pair: Pair) {
    assert_eq!(read(&pair.engine, &pair.bad), vec![pair.slip]);
    assert_eq!(read(&pair.engine, &pair.good), Vec::new());
}

/// The least damage `attack` (power and whether it flies) deals past `block` (whether it flies), by trying every block.
fn least(attack: &[(i32, bool)], block: &[bool]) -> i32 {
    let Some((flies, rest)) = block.split_first() else {
        return attack.iter().map(|(power, _)| power).sum();
    };
    let mut best = least(attack, rest);
    for at in 0..attack.len() {
        if *flies || !attack[at].1 {
            let mut left = attack.to_vec();
            left.remove(at);
            best = best.min(least(&left, rest));
        }
    }
    best
}

#[test]
fn sure_damage_is_what_the_best_blocks_let_through() {
    for seed in 0..300 {
        let mut rng = GameRng::substream(seed, 0x5AFE);
        let attack: Vec<(i32, bool)> = (0..=rng.below(5))
            .map(|_| (i32::try_from(rng.below(6)).unwrap(), rng.below(2) == 0))
            .collect();
        let block: Vec<bool> = (0..rng.below(5)).map(|_| rng.below(2) == 0).collect();
        let keys =
            |flies: bool| -> &'static [Keyword] { if flies { &[Keyword::Flying] } else { &[] } };
        let engine = Scenario::new(2)
            .at(5, 0, Step::DeclareAttackers)
            .battlefield(
                0,
                attack
                    .iter()
                    .enumerate()
                    .map(|(at, (power, flies))| {
                        ready(keyworded(&format!("A{at}"), *power, 4, keys(*flies)))
                    })
                    .collect::<Vec<_>>(),
            )
            .battlefield(
                1,
                block
                    .iter()
                    .enumerate()
                    .map(|(at, flies)| ready(keyworded(&format!("B{at}"), 1, 1, keys(*flies))))
                    .collect::<Vec<_>>(),
            )
            .build()
            .unwrap();
        let seen = Seen::new(engine.state(), pid(0));
        let bodies = seen.bodies();
        let ours: Vec<_> = bodies
            .iter()
            .filter(|body| body.controller == pid(0))
            .map(|body| body.id)
            .collect();
        assert_eq!(
            sure_damage(&seen, &bodies, &ours, pid(1)),
            least(&attack, &block),
            "{attack:?} past {block:?}"
        );
    }
}

/// How many of the boards with `outlet` and tapped creatures of its own the last seat to pass in an opponent's end step
/// sacrifices one on.
fn sacrificed(outlet: &str) -> usize {
    let mut given_up = 0;
    for seats in 2..=4 {
        for size in 2..=5 {
            let mut scenario = Scenario::new(seats).at(6, 1, Step::End).battlefield(
                0,
                [
                    tapped(card(outlet).unwrap()),
                    tapped(creature("Friend", 1, &[], size, size)),
                    tapped(creature("Other friend", 1, &[], 3, 3)),
                    ready(swamp()),
                    ready(swamp()),
                ],
            );
            // The player whose turn ends has attacked: their blockers are back once the next turn starts.
            for seat in 1..seats {
                let foe = || creature("Foe", 1, &[], 4, 4);
                let foes = (0..3).map(|_| {
                    if seat == 1 {
                        tapped(foe())
                    } else {
                        ready(foe())
                    }
                });
                // Within reach now, and no longer once they untap.
                let life = if seat == 1 { 3 } else { 20 };
                scenario = scenario.battlefield(seat, foes).life(seat, life);
            }
            let mut driver = Driver::from_scenario(scenario).unwrap();
            while driver.decision().unwrap().player != pid(0) {
                let decision = driver.decision().unwrap().clone();
                driver.answer(Driver::passive_answer(&decision)).unwrap();
            }
            let decision = driver.decision().unwrap().clone();
            let mut bot = brain(Level::Normal, 7, pid(0), false);
            let answer = bot.choose(&decision, Some(driver.engine()));
            given_up += usize::from(answer != Answer::Priority(PriorityAction::Pass));
        }
    }
    given_up
}

#[test]
fn nothing_is_sacrificed_for_the_turn_that_follows() {
    let outlets = [
        "Carrion Feeder",
        "Nantuko Husk",
        "Blood Bairn",
        "Goblin Bombardment",
    ];
    for outlet in outlets {
        assert_eq!(sacrificed(outlet), 0, "{outlet}");
    }
}

#[rstest]
fn a_kill_in_reach_that_cannot_be_paid_for_is_not_declared(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[values("Exalted Dragon", "Floodtide Serpent", "Grizzly Bears")] attacker: &str,
    #[values(
        None,
        Some("Ghostly Prison"),
        Some("Flooded Woodlands"),
        Some("Norn's Annex")
    )]
    tax: Option<&str>,
    #[values(0, 1, 3)] lands: usize,
) {
    let mut mine = vec![ready(card(attacker).unwrap())];
    mine.extend((0..lands).map(|_| tapped(forest())));
    let engine = Scenario::new(2)
        .at(5, 0, Step::DeclareAttackers)
        .battlefield(0, mine)
        .battlefield(1, tax.map(|name| ready(card(name).unwrap())))
        .life(1, 2)
        .build()
        .unwrap();
    let decision = engine.decision().unwrap().clone();
    let answer = brain(level, 7, pid(0), false).choose(&decision, Some(&engine));
    if matches!(decision.kind, DecisionKind::DeclareAttackers(_)) {
        let refused = apply_answer(&mut engine.clone(), &decision, answer.clone()).err();
        assert!(refused.is_none(), "{answer:?}: {refused:?}");
    }
}

/// A creature that has to attack goes at the opponent it can attack for nothing when the tax of the one it would kill
/// cannot be paid.
#[rstest]
fn a_creature_that_must_attack_does_not_wait_on_a_tax_no_one_can_pay(
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
    #[values("Ghostly Prison", "Norn's Annex")] tax: &str,
    #[values(1, 3)] beasts: usize,
) {
    let engine = Scenario::new(3)
        .at(5, 0, Step::DeclareAttackers)
        .battlefield(
            0,
            (0..beasts).map(|_| ready(card("Underworld Rage-Hound").unwrap())),
        )
        .battlefield(1, [ready(card(tax).unwrap())])
        .life(0, 2)
        .life(1, 2)
        .build()
        .unwrap();
    let decision = engine.decision().unwrap().clone();
    assert!(matches!(decision.kind, DecisionKind::DeclareAttackers(_)));
    let answer = brain(level, 7, pid(0), false).choose(&decision, Some(&engine));
    let refused = apply_answer(&mut engine.clone(), &decision, answer.clone()).err();
    assert!(refused.is_none(), "{answer:?}: {refused:?}");
}

/// The one untapped blocker is worth less than the giant, and with it gone the attack wins: a target before the own combat
/// is no slip when the combat says otherwise, and after it the same target is.
#[rstest]
#[case::before_the_attack(Step::Main1, 5, false)]
#[case::the_attack_does_not_win(Step::Main1, 30, true)]
#[case::after_it(Step::Main2, 5, true)]
fn a_target_is_judged_by_the_combat_ahead(
    #[case] step: Step,
    #[case] life: i32,
    #[case] slip: bool,
) {
    let mut mine: Vec<PresetPermanent> = (0..3).map(|_| ready(swamp())).collect();
    mine.push(ready(creature("Ours", 3, &[], 5, 5)));
    let theirs = [
        ready(creature("Blocker", 2, &[], 2, 2)),
        tapped(creature("Giant", 6, &[], 7, 7)),
    ];
    let scenario = Scenario::new(2)
        .at(5, 0, step)
        .hand(0, [card("Murder").unwrap()])
        .battlefield(0, mine)
        .battlefield(1, theirs)
        .life(1, life);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.begin_cast("Murder").unwrap();
    let decision = driver.decision().unwrap().clone();
    let DecisionKind::ChooseTargets(options) = &decision.kind else {
        panic!("no target");
    };
    let engine = driver.engine();
    let named = |target: &&Target| {
        let object = target.object().and_then(|at| engine.state().object(at.id));
        object.is_some_and(|object| object.card().name == "Blocker")
    };
    let blocker = *options.legal.iter().find(named).unwrap();
    let answer = Answer::ChooseTargets(TargetChoice::Targets(vec![blocker]));
    let found = read(engine, &answer);
    assert_eq!(found.contains(&Slip::WorsePick), slip, "{found:?}");
}

/// An X that counts targets is no smaller than it can be with one creature to aim at.
#[rstest]
#[case::one_creature(1, 1, false)]
#[case::a_second_is_left_out(2, 1, true)]
#[case::none_of_one(1, 0, true)]
fn an_x_is_as_big_as_its_targets_allow(
    #[case] creatures: usize,
    #[case] x: u32,
    #[case] slip: bool,
) {
    let mut mine: Vec<PresetPermanent> = (0..6).map(|_| ready(island())).collect();
    mine.extend((0..creatures).map(|_| ready(creature("Ours", 3, &[], 3, 3))));
    let scenario = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .hand(0, [card("Open into Wonder").unwrap()])
        .battlefield(0, mine);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.begin_cast("Open into Wonder").unwrap();
    let engine = driver.engine();
    let found = read(engine, &Answer::ChooseNumber(NumberChoice::Number(x)));
    assert_eq!(found.contains(&Slip::ZeroForX), slip, "{found:?}");
}

/// Several triggers that each ask for a life are answered one by one: the last life is never among what is paid.
#[rstest]
fn the_last_life_is_not_paid_for_cards(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[values(1, 2, 3, 8)] life: i32,
    #[values(1, 3, 5)] attackers: usize,
) {
    let mut mine = vec![ready(card("Gix, Yawgmoth Praetor").unwrap())];
    mine.extend((1..attackers).map(|_| ready(creature("Friend", 1, &[], 2, 2))));
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(5, 0, Step::DeclareAttackers)
            .battlefield(0, mine)
            .library(0, (0..20).map(|_| swamp()))
            .library(1, (0..20).map(|_| forest()))
            .life(0, life)
            .life(1, 40),
    )
    .unwrap();
    let mut bot = brain(level, 7, pid(0), false);
    let mut asked = 0;
    while driver.engine().state().turn().step() != Step::Main2 {
        let decision = driver.decision().unwrap().clone();
        let answer = match &decision.kind {
            DecisionKind::DeclareAttackers(options) => Answer::DeclareAttackers(
                options
                    .attackers
                    .iter()
                    .map(|option| (option.object, AttackTarget::Player(pid(1))))
                    .collect(),
            ),
            DecisionKind::YesNo(_) => {
                asked += 1;
                bot.choose(&decision, Some(driver.engine()))
            }
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer).unwrap();
    }
    assert_eq!(asked, attackers, "each creature that hits asks once");
    assert!(driver.engine().state().player(pid(0)).unwrap().life() > 0);
}

/// A yes that saves life is no payment, though less life is left after it than before.
#[rstest]
fn damage_is_prevented_whenever_that_is_offered(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[values(2, 4, 9, 20)] life: i32,
) {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(4, 1, Step::End)
            .battlefield(0, [ready(card("Battletide Alchemist").unwrap())])
            .battlefield(0, (0..2).map(|_| ready(swamp())))
            .battlefield(1, [ready(card("Karma").unwrap())])
            .library(0, (0..20).map(|_| swamp()))
            .library(1, (0..20).map(|_| forest()))
            .life(0, life),
    )
    .unwrap();
    let mut bot = brain(level, 7, pid(0), false);
    let mut asked = 0;
    while driver.engine().state().turn().step() != Step::Main1 {
        let decision = driver.decision().unwrap().clone();
        let answer = if matches!(decision.kind, DecisionKind::YesNo(_)) {
            asked += 1;
            bot.choose(&decision, Some(driver.engine()))
        } else {
            Driver::passive_answer(&decision)
        };
        driver.answer(answer).unwrap();
    }
    assert_eq!(asked, 1);
    let left = driver.engine().state().player(pid(0)).unwrap().life();
    assert_eq!(left, life - 1, "one of the two damage is prevented");
}

/// Seat 0's attack with `ours` 5/5 at a table where seat 1 has 13 life and seat 2 `second`, neither with a creature.
fn two_open(ours: usize, second: i32) -> Engine {
    Scenario::new(3)
        .at(9, 0, Step::DeclareAttackers)
        .battlefield(
            0,
            (0..ours)
                .map(|n| ready(creature(&format!("Ours {n}"), 5, &[], 5, 5)))
                .collect::<Vec<_>>(),
        )
        .life(1, 13)
        .life(2, second)
        .build()
        .unwrap()
}

#[test]
fn a_sure_kill_sends_what_it_does_not_need_at_the_next_player() {
    for ours in 3..10 {
        for second in [10, 25, 40] {
            let engine = two_open(ours, second);
            let sent = |sense: f64| -> [i32; 2] {
                let mut knobs = Knobs::TUNED;
                knobs.sense = sense;
                with_knobs(knobs, || {
                    let mut bot = brain(Level::Normal, 7, pid(0), false);
                    let answer = bot.choose(engine.decision().unwrap(), Some(&engine));
                    let Answer::DeclareAttackers(attack) = answer else {
                        panic!("no attack");
                    };
                    [1, 2].map(|seat| {
                        let at = AttackTarget::Player(pid(seat));
                        5 * i32::try_from(attack.iter().filter(|(_, to)| *to == at).count())
                            .unwrap()
                    })
                })
            };
            let (alone, split) = (sent(24.0), sent(99.0));
            assert!(
                split[0] >= 13 || split[1] >= second,
                "{ours} at {second}: {split:?} kills nobody"
            );
            assert_eq!(
                split[0] + split[1],
                5 * i32::try_from(ours).unwrap(),
                "{ours} at {second}: some stay home"
            );
            assert!(split[0].min(split[1]) >= alone[0].min(alone[1]));
            if ours >= 6 {
                assert!(
                    split[0].min(split[1]) > 0,
                    "{ours} at {second}: all at one player"
                );
            }
        }
    }
}

#[test]
fn twice_a_kill_beside_an_open_player_is_named() {
    let engine = two_open(8, 40);
    let Some(DecisionKind::DeclareAttackers(options)) = engine.decision().map(|d| &d.kind) else {
        panic!("no attack");
    };
    let at = |second: usize| {
        let target = |n: usize| AttackTarget::Player(pid(if n < second { 2 } else { 1 }));
        let attack = options
            .attackers
            .iter()
            .enumerate()
            .map(|(n, option)| (option.object, target(n)));
        Answer::DeclareAttackers(attack.collect())
    };
    assert_eq!(read(&engine, &at(0)), vec![Slip::Overkill]);
    assert_eq!(read(&engine, &at(4)), Vec::new());
}

#[test]
fn life_the_next_attacks_need_is_not_paid_for_cards() {
    for (life, theirs, paid) in [
        (20, 0, true),
        (20, 2, true),
        (8, 6, false),
        (6, 0, false),
        (12, 11, false),
    ] {
        let mut hand = vec![card("Night's Whisper").unwrap()];
        hand.push(swamp());
        let engine = Scenario::new(2)
            .at(9, 0, Step::Main2)
            .hand(0, hand)
            .library(0, vec![swamp(); 20])
            .battlefield(0, vec![ready(swamp()); 5])
            .battlefield(1, vec![ready(creature("Attacker", 3, &[], 1, 1)); theirs])
            .life(0, life)
            .build()
            .unwrap();
        let mut driver = Driver::new(engine).unwrap();
        let mut bot = brain(Level::Normal, 7, pid(0), false);
        while driver.engine().state().turn().number() == 9 {
            let decision = driver.decision().unwrap().clone();
            let answer = if decision.player == pid(0) {
                bot.choose(&decision, Some(driver.engine()))
            } else {
                Driver::passive_answer(&decision)
            };
            driver.answer(answer).unwrap();
        }
        let left = driver.engine().state().player(pid(0)).unwrap().life();
        assert_eq!(left < life, paid, "{life} life against {theirs} attackers");
    }
}
