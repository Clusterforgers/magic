//! Goal: each rule on trial changes the positions it is for at every size of them, and leaves the ones beside them: the
//! evaluation reads commander damage, evasion, trample and the graveyard, burn in hand counts together, and a fight's
//! tricks, triggers and dead are used.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::keyword::Keyword;
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::format::Commander;
use mtg_engine::turn::Step;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::eval::{self, Weights, among_several, facing, pressure};
use mtg_testkit::brain::knobs::{Knobs, Rule, on_trial, with_knobs};
use mtg_testkit::brain::sim::Search;
use mtg_testkit::brain::suite::{cases, run};
use mtg_testkit::brain::{HeuristicBot, Level, SeatBrain, Seen, Settings, brain};
use mtg_testkit::cards::{free_creature, island, keyworded, mountain, plains};
use mtg_testkit::commander_cards::legend;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// Runs `work` with rule `number` in play, or without any rule on trial for 0.
fn trying<T>(number: u32, work: impl FnOnce() -> T) -> T {
    let knobs = Knobs {
        trial: on_trial(number),
        ..Knobs::TUNED
    };
    with_knobs(knobs, work)
}

/// The damage seat 1's 4/4 with `keys` threatens seat 0 with, who has a 3/3 that could block.
fn threatened(keys: &[Keyword], rule: u32) -> i32 {
    let engine = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .battlefield(0, vec![ready(free_creature("Wall", 3, 3)), ready(island())])
        .battlefield(1, vec![ready(keyworded("Raider", 4, 4, keys))])
        .build()
        .unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    trying(rule, || {
        pressure(
            &seen,
            &seen.bodies(),
            seen.team_of(pid(1)),
            seen.team_of(pid(0)),
        )
    })
}

#[rstest]
#[case::plain(&[], 131, 0)]
#[case::shadow(&[Keyword::Shadow], 131, 4)]
#[case::fear(&[Keyword::Fear], 131, 4)]
#[case::skulk(&[Keyword::Skulk], 131, 0)]
#[case::horsemanship(&[Keyword::Horsemanship], 131, 4)]
#[case::menace(&[Keyword::Menace], 131, 4)]
#[case::flying(&[Keyword::Flying], 131, 4)]
#[case::trample(&[Keyword::Trample], 132, 1)]
#[case::deadly_trample(&[Keyword::Trample, Keyword::Deathtouch], 132, 3)]
#[case::trample_twice(&[Keyword::Trample, Keyword::DoubleStrike], 132, 5)]
fn an_attack_is_read_by_who_may_block_it(
    #[case] keys: &[Keyword],
    #[case] rule: u32,
    #[case] damage: i32,
) {
    assert_eq!(threatened(keys, rule), damage);
}

/// Seat 0 in its main phase with `bolts` Lightning Bolts and `lands`, seat 1 at `life` behind three creatures.
fn bolts(bolts: usize, lands: usize, life: i32) -> Engine {
    Scenario::new(2)
        .at(5, 0, Step::Main1)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .hand(0, vec![card("Lightning Bolt").unwrap(); bolts])
        .battlefield(0, vec![ready(mountain()); lands])
        .battlefield(1, vec![ready(free_creature("Foe", 3, 3)); 3])
        .life(1, life)
        .build()
        .unwrap()
}

/// Whether seat 0, a Normal bot, has won before the turn is over; the other seat passes.
fn wins_this_turn(mut table: Engine, rule: u32) -> bool {
    let mut bot = brain(Level::Normal, 7, pid(0), false);
    let turn = table.state().turn().number();
    for _ in 0..80 {
        let Some(decision) = table.decision().cloned() else {
            break;
        };
        if table.state().turn().number() != turn {
            break;
        }
        let answer = if decision.player == pid(0) {
            trying(rule, || bot.choose(&decision, Some(&table)))
        } else {
            match &decision.kind {
                DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
                DecisionKind::DeclareBlockers(options) => {
                    Answer::DeclareBlockers(options.legal_blocks())
                }
                other => panic!("{other:?}"),
            }
        };
        apply_answer(&mut table, &decision, answer).unwrap();
    }
    !table.state().is_alive(PlayerId::from_index(1))
}

#[rstest]
#[case::two_for_five(2, 2, 5, true)]
#[case::two_for_six(2, 6, 6, true)]
#[case::three_for_nine(3, 3, 9, true)]
#[case::four_for_twelve(4, 4, 12, true)]
#[case::one_short(3, 6, 10, false)]
#[case::no_mana_for_the_last(3, 2, 9, false)]
fn burn_in_hand_kills_together(
    #[case] held: usize,
    #[case] lands: usize,
    #[case] life: i32,
    #[case] wins: bool,
) {
    assert_eq!(wins_this_turn(bolts(held, lands, life), 134), wins);
}

/// Each case of the suite a rule on trial is for, and those beside it that stay as they are.
#[rstest]
#[case(136, "sacrifice_what_dies_anyway", &[])]
#[case(138, "attack_for_the_triggers_that_kill", &["no_attack_for_triggers_that_do_not"])]
#[case(139, "exert_for_the_second_combat", &[])]
fn a_rule_makes_the_move_it_is_for(#[case] rule: u32, #[case] makes: &str, #[case] keeps: &[&str]) {
    let passes = |name: &str, rule: u32| {
        let case = cases().into_iter().find(|case| case.name == name).unwrap();
        trying(rule, || {
            let mut bot = brain(Level::Normal, 1, pid(0), false);
            run(&case, &mut *bot).unwrap().passed
        })
    };
    assert!(passes(makes, rule), "{makes}");
    for kept in keeps {
        assert!(passes(kept, rule), "{kept}");
    }
}

/// What seat 0 makes of a table where it has just cast `spell` with its `lands`, a five-drop still in hand, less what it
/// makes of the same table without the rule.
fn charged(spell: &str, lands: usize, held: usize) -> f64 {
    let mut table = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .hand(0, {
            let mut hand = vec![card(spell).unwrap()];
            hand.extend(vec![free_creature("Giant", 5, 5); held]);
            hand.extend(vec![card("Murder").unwrap(); held]);
            hand
        })
        .battlefield(0, vec![ready(mtg_testkit::cards::swamp()); lands])
        .battlefield(1, vec![ready(free_creature("Foe", 3, 3))])
        .build()
        .unwrap();
    for _ in 0..12 {
        let Some(decision) = table.decision().cloned() else {
            break;
        };
        let cast = match &decision.kind {
            DecisionKind::Priority(options) => {
                let named = |id: &&mtg_core::ids::ObjectId| {
                    let object = table.state().object(**id);
                    object.is_some_and(|object| object.card().name == spell)
                };
                match options.castable.iter().find(named) {
                    Some(id) => Answer::Priority(PriorityAction::CastSpell(*id)),
                    None if table.state().stack().is_empty() => break,
                    None => Answer::Priority(PriorityAction::Pass),
                }
            }
            DecisionKind::PayMana(_) => Answer::PayMana(mtg_engine::decision::PayChoice::Auto),
            other => panic!("{other:?}"),
        };
        apply_answer(&mut table, &decision, cast).unwrap();
    }
    let seen = Seen::new(table.state(), pid(0));
    let value = |rule| trying(rule, || mtg_testkit::brain::eval::evaluate(&seen));
    value(142) - value(0)
}

#[rstest]
#[case::a_reckoning("Bontu's Last Reckoning", 3, 1, true)]
#[case::nothing_else_to_cast("Bontu's Last Reckoning", 3, 0, false)]
#[case::lands_that_untap("Night's Whisper", 2, 1, false)]
fn lands_that_stay_tapped_cost_what_the_hand_needs(
    #[case] spell: &str,
    #[case] lands: usize,
    #[case] held: usize,
    #[case] costs: bool,
) {
    let charged = charged(spell, lands, held);
    assert_eq!(charged < -0.5, costs, "{charged}");
    assert!(costs || charged.abs() < 1e-9, "{charged}");
}

/// Whether Normal casts its creature with `lands` Islands and a Counterspell in hand, seat 1 holding `held` cards and
/// having `theirs` Islands.
fn casts_the_creature(lands: usize, held: usize, theirs: usize, rule: u32) -> bool {
    let table = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .hand(
            0,
            vec![
                card("Counterspell").unwrap(),
                mtg_testkit::cards::creature("Sailor", 2, &[], 2, 2),
            ],
        )
        .hand(1, vec![plains(); held])
        .battlefield(0, vec![ready(island()); lands])
        .battlefield(1, vec![ready(island()); theirs])
        .build()
        .unwrap();
    let decision = table.decision().cloned().unwrap();
    let mut bot = brain(Level::Normal, 7, pid(0), false);
    let answer = trying(rule, || bot.choose(&decision, Some(&table)));
    matches!(answer, Answer::Priority(PriorityAction::CastSpell(id))
        if table.state().object(id).is_some_and(|object| object.card().name == "Sailor"))
}

#[rstest]
#[case::nothing_to_stop(3, 0, true)]
#[case::both_fit(4, 5, true)]
fn a_counterspell_waits_for_a_card(#[case] lands: usize, #[case] held: usize, #[case] casts: bool) {
    assert_eq!(casts_the_creature(lands, held, 3, 135), casts);
}

/// What the cards in seat 0's graveyard add to its evaluation by the rule.
fn in_the_graveyard(cards: &[&str]) -> f64 {
    let table = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .graveyard(
            0,
            cards
                .iter()
                .map(|name| card(name).unwrap())
                .collect::<Vec<_>>(),
        )
        .battlefield(0, vec![ready(island()); 3])
        .build()
        .unwrap();
    let seen = Seen::new(table.state(), pid(0));
    let value = |rule| trying(rule, || mtg_testkit::brain::eval::evaluate(&seen));
    value(133) - value(0)
}

#[rstest]
#[case(&["Lightning Bolt", "Murder"], 0)]
#[case(&["Faithless Looting"], 1)]
#[case(&["Faithless Looting", "Deep Analysis", "Lightning Bolt"], 2)]
#[case(&["Deep Analysis"; 9], 4)]
fn a_graveyard_counts_the_cards_used_from_it(#[case] cards: &[&str], #[case] counted: u32) {
    let each = in_the_graveyard(&["Deep Analysis"]);
    assert!(each > 0.5 && each < 2.2, "less than a card in hand: {each}");
    let worth = in_the_graveyard(cards);
    assert!((worth - each * f64::from(counted)).abs() < 1e-9, "{worth}");
}

/// Whether seat 0 pays to ignore the Aura that keeps its one creature from attacking, with `graves` cards in its
/// graveyard and seat 1 at `life`.
fn pays_to_attack(aura: &str, graves: usize, life: i32, rule: u32) -> bool {
    let table = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .graveyard(0, vec![plains(); graves])
        .battlefield(0, vec![ready(free_creature("Bear", 4, 4))])
        .battlefield(
            1,
            [mtg_testkit::attached_to(ready(card(aura).unwrap()), 0, 0)],
        )
        .life(1, life)
        .build()
        .unwrap();
    let decision = table.decision().cloned().unwrap();
    let mut bot = brain(Level::Normal, 7, pid(0), false);
    let answer = trying(rule, || bot.choose(&decision, Some(&table)));
    matches!(answer, Answer::Priority(PriorityAction::IgnoreEffect(_)))
}

#[rstest]
#[case::frees_the_attack(3, 4, 141, true)]
#[case::cannot_be_paid(2, 4, 141, false)]
#[case::not_looked_at(3, 4, 0, false)]
fn an_effect_is_ignored_for_the_attack_it_frees(
    #[case] graves: usize,
    #[case] life: i32,
    #[case] rule: u32,
    #[case] pays: bool,
) {
    assert_eq!(pays_to_attack("Lost in Thought", graves, life, rule), pays);
}

/// What one hit of a commander with `power` adds to its owner's evaluation by the rule, both players at 40 life before.
fn hit_by_a_commander(power: i32) -> f64 {
    let scenario = Scenario::new(2)
        .format(Arc::new(Commander))
        .commanders(0, [legend("Cmd", 0, &[], power, power)]);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.cast("Cmd").unwrap();
    while !driver.state().stack().is_empty() {
        driver.answer_passively().unwrap();
    }
    driver.idle_until(3, Step::DeclareAttackers).unwrap();
    driver.attack(&[("Cmd", 1)]).unwrap();
    driver.idle_until(3, Step::EndCombat).unwrap();
    let seen = Seen::new(driver.state(), pid(0));
    let value = |rule| trying(rule, || mtg_testkit::brain::eval::evaluate(&seen));
    value(130) - value(0)
}

#[rstest]
fn a_commander_that_has_hit_is_nearer_to_the_kill() {
    let gained = [1, 5, 10, 15, 20].map(hit_by_a_commander);
    assert!(gained[0] >= 0.0 && gained[4] > 5.0, "{gained:?}");
    assert!(gained.is_sorted(), "{gained:?}");
}

/// The damage seat 0's 3/3 threatens seat 1 with in `step` of its turn, where a 4/4 could block, tapped or not.
fn threatens(tapped: bool, step: Step, rule: u32) -> i32 {
    let wall = free_creature("Wall", 4, 4);
    let engine = Scenario::new(2)
        .at(5, 0, step)
        .battlefield(0, vec![ready(free_creature("Raider", 3, 3))])
        .battlefield(
            1,
            vec![if tapped {
                mtg_testkit::tapped(wall)
            } else {
                ready(wall)
            }],
        )
        .build()
        .unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    trying(rule, || {
        pressure(
            &seen,
            &seen.bodies(),
            seen.team_of(pid(0)),
            seen.team_of(pid(1)),
        )
    })
}

#[rstest]
#[case::tapped_before_combat(true, Step::Main1, 155, 3)]
#[case::untapped(false, Step::Main1, 155, 0)]
#[case::after_combat(true, Step::Main2, 155, 0)]
#[case::without_the_rule(true, Step::Main1, 0, 0)]
fn a_tapped_creature_does_not_block_the_attack_to_come(
    #[case] tapped: bool,
    #[case] step: Step,
    #[case] rule: u32,
    #[case] damage: i32,
) {
    assert_eq!(threatens(tapped, step, rule), damage);
}

/// Whether seat 0 at `life`, one of `seats`, puts its 2/2 in front of the 5/5 that attacks it, with rule 156 or without.
fn throws_a_blocker(seats: usize, power: i32, life: i32, beset: bool) -> bool {
    let mut table = Scenario::new(seats)
        .at(5, 1, Step::DeclareAttackers)
        .battlefield(0, vec![ready(free_creature("Guard", 2, 2))])
        .battlefield(1, vec![ready(free_creature("Raider", power, 5))])
        .life(0, life);
    for seat in 0..seats {
        table = table.library(seat, vec![plains(); 30]);
    }
    let mut table = table.build().unwrap();
    let mut bot = brain(Level::Normal, 7, pid(0), false);
    for _ in 0..20 {
        let decision = table.decision().cloned().unwrap();
        let answer = match &decision.kind {
            DecisionKind::DeclareAttackers(options) => Answer::DeclareAttackers(vec![(
                options.attackers[0].object,
                mtg_engine::combat::AttackTarget::Player(pid(0)),
            )]),
            DecisionKind::DeclareBlockers(_) => {
                let Answer::DeclareBlockers(blocks) =
                    with_knobs(Knobs::playing(Rule::Beset, beset), || {
                        bot.choose(&decision, Some(&table))
                    })
                else {
                    panic!("no blocks");
                };
                return !blocks.is_empty();
            }
            _ => Answer::Priority(PriorityAction::Pass),
        };
        apply_answer(&mut table, &decision, answer).unwrap();
    }
    panic!("no blocks were asked for");
}

/// Among several opponents rule 156 gives up a creature for the seat's life sooner, in a duel nothing changes.
#[rstest]
#[case::a_duel_small(2, 3, 6, 6)]
#[case::a_duel(2, 5, 16, 16)]
#[case::a_duel_big(2, 8, 39, 39)]
#[case::three_players(3, 5, 6, 9)]
#[case::a_table(4, 5, 5, 8)]
#[case::a_table_big(4, 8, 11, 19)]
fn a_beset_seat_blocks_from_a_higher_life(
    #[case] seats: usize,
    #[case] power: i32,
    #[case] plain: i32,
    #[case] beset: i32,
) {
    for (rule, highest) in [(false, plain), (true, beset)] {
        for life in [1, highest] {
            assert!(throws_a_blocker(seats, power, life, rule), "{rule} {life}");
        }
        assert!(!throws_a_blocker(seats, power, highest + 1, rule), "{rule}");
    }
}

/// Whether seat 0, one of `seats`, attacks with the Daemogoth Titan that costs it a creature, its other creature having
/// `size`; it plays its fights on at any table, among several opponents or nowhere.
fn sends_the_titan(seats: usize, size: i32, compared: bool, melee: bool) -> bool {
    let mut table = Scenario::new(seats)
        .at(5, 0, Step::DeclareAttackers)
        .battlefield(
            0,
            vec![
                ready(card("Daemogoth Titan").unwrap()),
                ready(free_creature("Friend", size, size)),
            ],
        );
    for seat in 1..seats {
        table = table.battlefield(seat, vec![ready(free_creature("Token", 1, 1)); 2]);
    }
    for seat in 0..seats {
        table = table.library(seat, vec![plains(); 30]);
    }
    let table = table.build().unwrap();
    let decision = table.decision().cloned().unwrap();
    let settings = Settings {
        combat_search: compared,
        melee,
        ..Settings::NORMAL.untimed()
    };
    let mut bot = HeuristicBot::new(7, pid(0), settings);
    let Answer::DeclareAttackers(attack) = bot.choose(&decision, Some(&table)) else {
        panic!("no attack was asked for");
    };
    attack.iter().any(|(sent, _)| {
        (table.state().object(*sent)).is_some_and(|object| object.card().name == "Daemogoth Titan")
    })
}

/// Where the seat compares its attacks by playing them on, an attack that costs a creature of size `from` and more is not
/// made; in a duel a 1/1 is worth the attack. Normal compares them among several opponents alone.
#[rstest]
#[case::a_duel_that_compares_nothing(2, false, false, 99)]
#[case::a_duel_as_normal_plays(2, false, true, 99)]
#[case::a_duel(2, true, false, 3)]
#[case::a_table_that_compares_nothing(4, false, false, 99)]
#[case::a_table_as_normal_plays(4, false, true, 1)]
#[case::a_table(4, true, false, 1)]
fn a_costly_attack_stays_home(
    #[case] seats: usize,
    #[case] compared: bool,
    #[case] melee: bool,
    #[case] from: i32,
    #[values(1, 3, 5, 8, 12)] size: i32,
) {
    assert_eq!(sends_the_titan(seats, size, compared, melee), size < from);
}

/// Rule 154 holds mana for an answer only against an opponent with the mana for a spell worth it.
#[rstest]
fn mana_is_held_for_what_can_come(
    #[values(2, 3)] lands: usize,
    #[values(0, 1, 3, 5, 8, 12)] theirs: usize,
) {
    assert!(!casts_the_creature(lands, 5, theirs, 0));
    assert_eq!(casts_the_creature(lands, 5, theirs, 154), theirs < 12);
}

/// Normal minds its life where several other teams play and compares its fights there and in Two-Headed Giant: not in a
/// duel, not against another single team, and not for or against a boss.
#[rstest]
#[case::a_duel(2, None, false, false)]
#[case::three_players(3, None, true, true)]
#[case::a_pod(4, None, true, true)]
#[case::two_headed_giant(4, Some((TeamMode::TwoHeadedGiant, 2, 2)), false, true)]
#[case::two_teams(4, Some((TeamMode::Teams, 2, 2)), false, false)]
#[case::three_teams(6, Some((TeamMode::Teams, 3, 2)), true, true)]
#[case::a_boss_and_its_heroes(4, Some((TeamMode::SharedTurns, 2, 2)), false, false)]
fn fights_are_compared_where_more_than_two_seats_fight(
    #[case] seats: usize,
    #[case] teams: Option<(TeamMode, u32, u32)>,
    #[case] several: bool,
    #[case] compared: bool,
) {
    let house = HouseRules {
        teams: teams.map(|(mode, count, size)| Teams::even(mode, count, size)),
        ..HouseRules::default()
    };
    let engine = Scenario::new(seats).house_rules(house).build().unwrap();
    for seat in 0..seats {
        let seen = Seen::new(engine.state(), pid(seat));
        assert_eq!(facing(&seen, false, among_several), several, "seat {seat}");
        let search = Search::new(pid(seat), Settings::NORMAL, 7);
        assert_eq!(facing(&seen, false, || search.compares_fights()), compared);
        let hard = Search::new(pid(seat), Settings::HARD, 7);
        assert!(facing(&seen, true, || hard.compares_fights()));
    }
}

/// What the attacks to come cost seat 0 at `life`, one of `seats`, in its evaluation with `rule`: each of the other seats
/// in `raiders` has a creature of `power`, and seat 0 a wall for the first of them or none.
fn costs(seats: usize, life: i32, raiders: usize, power: i32, wall: bool, rule: u32) -> f64 {
    let mut table = Scenario::new(seats).at(5, 0, Step::Main1).life(0, life);
    if wall {
        table = table.battlefield(0, vec![ready(free_creature("Wall", 0, 50))]);
    }
    for seat in 1..=raiders {
        table = table.battlefield(seat, vec![ready(free_creature("Raider", power, 5))]);
    }
    let engine = table.build().unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    trying(rule, || {
        facing(&seen, false, || {
            let mut terms = eval::terms(&seen);
            let threatened = terms.score(&Weights::NORMAL);
            terms.threats.clear();
            terms.score(&Weights::NORMAL) - threatened
        })
    })
}

/// By rule 157 no attack a seat lives through costs as much as one that kills it, at any life; without it the attack that
/// leaves one life costs more at a high one. A duel is read as before.
#[rstest]
fn death_costs_more_than_a_single_life_left(#[values(2, 5, 12, 20, 30, 37, 40)] life: i32) {
    let killed_by = |seats, rule| costs(seats, life, 1, life, false, rule);
    let left_one = |seats, rule| costs(seats, life, 1, life - 1, false, rule);
    for seats in [3, 4] {
        assert!(killed_by(seats, 157) > left_one(seats, 157), "{seats}");
        assert_eq!(killed_by(seats, 0) < left_one(seats, 0), life >= 30);
    }
    assert!((killed_by(2, 157) - killed_by(2, 0)).abs() < 1e-9);
}

/// By rule 157 each further deadly attack costs less than the one before, and all of them less than the seat has.
#[test]
fn a_seat_dies_once() {
    let [one, two, three] = [1, 2, 3].map(|raiders| costs(4, 20, raiders, 30, false, 157));
    assert!(one > two - one && two - one > three - two && three > two);
    assert!((three - one * 1.75).abs() < 1e-9, "{one} {three}");
}

/// By rule 158 a third of the power a wall stops counts among several opponents, and nothing of it in a duel.
#[rstest]
fn a_wall_is_not_trusted_whole(
    #[values(2, 3, 4)] seats: usize,
    #[values(1, 2, 3, 7, 12, 30)] power: i32,
) {
    let (plain, feared) = (
        costs(seats, 20, 1, power, true, 0),
        costs(seats, 20, 1, power, true, 158),
    );
    assert!(plain.abs() < 1e-9, "{plain}");
    let open = costs(seats, 20, 1, power / 3, false, 0);
    let counted = if seats > 2 { open } else { 0.0 };
    assert!((feared - counted).abs() < 1e-9, "{feared} {counted}");
}

/// By rule 159 a harder attack never costs less, a faint one no more than the life it takes, and one a seat just lives
/// through at least four fifths of what one that just kills it does.
#[rstest]
fn danger_grows_with_the_attack(#[values(3, 4)] seats: usize, #[values(20, 30, 40)] life: i32) {
    let cost = |power| costs(seats, life, 1, power, false, 159);
    let all: Vec<f64> = (0..=3 * life).map(cost).collect();
    assert!(all.is_sorted_by(|a, b| *a <= b + 1e-9), "{all:?}");
    let at = |power: i32| all[usize::try_from(power).unwrap()];
    assert!(at(life) - at(life - 1) < 0.2 * at(life), "{all:?}");
    assert!((at(1) - costs(seats, life, 1, 1, false, 0)).abs() < 0.5);
    assert!(at(2 * life) > 1.5 * at(life) && at(3 * life) - at(2 * life) < 1e-9);
}
