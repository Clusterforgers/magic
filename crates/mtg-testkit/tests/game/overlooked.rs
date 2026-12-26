//! Goal: the finder of overlooked moves compares every legal attack at every defender and every play the engine offers, takes no answer the engine refuses, proves a planted better move by the games played on from it and none where the bot already makes it, names why the bot left it out, and finds a sampled decision again.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::value::CounterKind;
use mtg_core::house::HouseRules;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::windows::Windows;
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::brain_decks::{Duel, duel_setup};
use mtg_testkit::cards::{free_creature, plains};
use mtg_testkit::corpus::card;
use mtg_testkit::overlooked::cause::cause;
use mtg_testkit::overlooked::sample::{Limits, find, picked, sample};
use mtg_testkit::overlooked::wide::{attack_of, key};
use mtg_testkit::overlooked::{Care, Cause, Examined, Sort, Spot, examine, wide};
use mtg_testkit::{Scenario, ready, with_counters};
use rstest::rstest;

/// What a list of cards offers with each of them.
type Play = fn(ObjectId) -> PriorityAction;

/// A comparison that finds a big gain in a second or two.
fn care() -> Care {
    Care {
        looks: vec![16, 32],
        seconds: f64::INFINITY,
        ..Care::usual()
    }
}

/// Seat 0 attacks with `own` 4/4s at `life`; seat 1 has `loyalty` on a planeswalker that deals 2 to each opponent
/// every turn, and `other` life.
fn besieged(own: usize, life: i32, loyalty: u32, other: i32) -> Engine {
    let own = (0..own).map(|n| ready(free_creature(&format!("Own {n}"), 4, 4)));
    let walker = ready(card("Chandra, Torch of Defiance").unwrap());
    Scenario::new(2)
        .at(5, 0, Step::DeclareAttackers)
        .library(0, vec![plains(); 40])
        .library(1, vec![plains(); 40])
        .battlefield(0, own.collect::<Vec<_>>())
        .battlefield(
            1,
            vec![with_counters(walker, CounterKind::Loyalty, loyalty)],
        )
        .life(0, life)
        .life(1, other)
        .build()
        .unwrap()
}

/// The decision pending in `engine`, answered with `chosen`.
fn spot(engine: Engine, chosen: Answer) -> Spot {
    let sort = Sort::of(&engine, engine.decision().unwrap()).unwrap();
    Spot {
        engine,
        chosen,
        tried: Vec::new(),
        nth: 0,
        sort,
        weight: 1.0,
    }
}

/// Every attacker of the pending attack sent to a defender `at` picks.
fn all_at(engine: &Engine, at: impl Fn(&AttackTarget) -> bool) -> Answer {
    let DecisionKind::DeclareAttackers(options) = &engine.decision().unwrap().kind else {
        panic!("no attack is asked");
    };
    let sent = options.attackers.iter().filter_map(|option| {
        let defender = option.defenders.iter().find(|defender| at(defender))?;
        Some((option.object, *defender))
    });
    Answer::DeclareAttackers(sent.collect())
}

fn at_player(at: &AttackTarget) -> bool {
    matches!(at, AttackTarget::Player(_))
}

fn at_walker(at: &AttackTarget) -> bool {
    !at_player(at)
}

fn proven(seen: &Examined) -> bool {
    let better = seen.better.as_ref();
    better.is_some_and(|better| better.finalist.fresh.proven())
}

#[rstest]
fn every_attack_and_every_play_offered_is_compared(
    #[values(2, 4)] seats: usize,
    #[values(1, 2, 3)] seed: u64,
) {
    let decks: Vec<Duel> = (0..seats)
        .map(|seat| Duel::ALL[(seat + usize::try_from(seed).unwrap()) % Duel::ALL.len()])
        .collect();
    let mut table = Engine::new(duel_setup(&decks, seed, HouseRules::default()).unwrap()).unwrap();
    let mut players: Vec<_> = (0..seats)
        .map(|at| brain(Level::Easy, seed, PlayerId::from_index(at), false))
        .collect();
    let (mut attacks, mut plays) = (0, 0);
    for asked in 0..500 * seats as u64 {
        let Some(decision) = table.decision().cloned() else {
            break;
        };
        let answer = players[decision.player.index()].choose(&decision, Some(&table));
        // Every attack is looked at and one in three of the others, or the first attacks of a pod take a minute.
        let attack = matches!(decision.kind, DecisionKind::DeclareAttackers(_));
        if !attack && asked % 3 > 0 {
            apply_answer(&mut table, &decision, answer).unwrap();
            continue;
        }
        let state = table.state().clone();
        let kept = wide(&table, &decision, &answer, usize::MAX, asked).answers;
        assert_eq!(kept[0], answer);
        for (at, other) in kept.iter().enumerate().skip(1) {
            assert!(table.clone().apply(other.clone()).is_ok(), "{other:?}");
            let same = |earlier: &Answer| key(&state, earlier) == key(&state, other);
            assert!(!kept[..at].iter().any(same), "twice: {other:?}");
        }
        let held: Vec<String> = kept.iter().map(|answer| key(&state, answer)).collect();
        let mut wanted = Vec::new();
        match &decision.kind {
            DecisionKind::DeclareAttackers(options) => {
                for option in &options.attackers {
                    for defender in &option.defenders {
                        wanted.push(Answer::DeclareAttackers(vec![(option.object, *defender)]));
                    }
                }
                attacks += wanted.len();
            }
            DecisionKind::Priority(options) => {
                let mut offered = vec![PriorityAction::Pass];
                let lists: [(&Vec<ObjectId>, Play); 6] = [
                    (&options.playable_lands, PriorityAction::PlayLand),
                    (&options.castable, PriorityAction::CastSpell),
                    (&options.suspendable, PriorityAction::Suspend),
                    (&options.foretellable, PriorityAction::Foretell),
                    (&options.plottable, PriorityAction::Plot),
                    (&options.turnable, PriorityAction::TurnFaceUp),
                ];
                for (cards, play) in lists {
                    offered.extend(cards.iter().map(|card| play(*card)));
                }
                offered.extend(
                    options
                        .abilities
                        .iter()
                        .copied()
                        .map(PriorityAction::Activate),
                );
                wanted.extend(offered.into_iter().map(Answer::Priority));
                plays += wanted.len();
            }
            _ => {}
        }
        for answer in wanted {
            let taken = table.clone().apply(answer.clone()).is_ok();
            let compared = held.contains(&key(&state, &answer));
            assert_eq!(compared, taken, "{answer:?}");
        }
        apply_answer(&mut table, &decision, answer).unwrap();
    }
    assert!(attacks > 0 && plays > 0, "{attacks} attacks, {plays} plays");
}

/// The next turn of the planeswalker kills seat 0, who needs many to kill its controller: an attack on it a turn later
/// (`Rule::Walkers`) is too late.
#[rstest]
#[case::one_attacker(1, 2, 2, 40)]
#[case::two_attackers(2, 2, 3, 40)]
fn the_attack_on_a_planeswalker_is_found(
    #[case] own: usize,
    #[case] life: i32,
    #[case] loyalty: u32,
    #[case] other: i32,
) {
    let table = besieged(own, life, loyalty, other);
    let chosen = all_at(&table, at_player);
    let seen = examine(&spot(table, chosen), &care(), 5).unwrap();
    assert!(proven(&seen), "{seen:?}");
    let better = seen.better.unwrap();
    // `Rule::Walkers` offers the attack; the level weighs it by its own numbers.
    assert!(matches!(better.cause, Cause::Cut(_)), "{:?}", better.cause);
    assert!(better.kind.contains("planeswalker"), "{}", better.kind);
}

/// The attack that already wins, and the one on the planeswalker, leave nothing to find.
#[rstest]
#[case::it_kills(besieged(2, 6, 2, 8), at_player)]
#[case::the_planeswalker_already(besieged(1, 6, 2, 40), at_walker)]
fn nothing_is_found_where_the_bot_plays_the_best(
    #[case] table: Engine,
    #[case] at: fn(&AttackTarget) -> bool,
) {
    let chosen = all_at(&table, at);
    let seen = examine(&spot(table, chosen), &care(), 5).unwrap();
    assert!(!proven(&seen), "{seen:?}");
}

/// Staying home with a lethal attack, passing with a lethal burn in hand.
#[test]
fn a_kill_left_lying_is_found() {
    let table = besieged(2, 2, 4, 8);
    let seen = examine(
        &spot(table, Answer::DeclareAttackers(Vec::new())),
        &care(),
        9,
    )
    .unwrap();
    assert!(proven(&seen), "{seen:?}");
    let answer = seen.better.unwrap().finalist;
    assert!(answer.wins.mean() > 0.9);
}

/// The letter of the cause: an attack no list holds, one Normal has listed but compares with nothing, one it simulated
/// and judged lower, one it simulated and judged better by the evaluation without playing it.
#[rstest]
#[case::no_list(at_walker, false, [Some(3.0), Some(3.0)], 'A')]
#[case::not_compared(at_player, false, [Some(3.0), Some(3.0)], 'C')]
#[case::judged_lower(at_player, true, [Some(-1.0), Some(3.0)], 'B')]
#[case::judged_better(at_player, true, [Some(3.0), Some(3.0)], 'C')]
#[case::not_simulated_now(at_player, true, [None, Some(3.0)], 'B')]
fn a_better_move_has_one_cause(
    #[case] at: fn(&AttackTarget) -> bool,
    #[case] simulated: bool,
    #[case] gains: [Option<f64>; 2],
    #[case] letter: char,
) {
    let table = besieged(2, 20, 4, 20);
    let better = all_at(&table, at);
    let tried = if simulated {
        vec![better.clone()]
    } else {
        Vec::new()
    };
    let decision = table.decision().unwrap().clone();
    assert_eq!(
        cause(&table, &decision, &better, &tried, gains).letter(),
        letter
    );
}

/// The decisions a caller asks for are picked, no more than it wants, each where [`find`] finds it again.
#[test]
fn picked_decisions_are_those_asked_for() {
    let game = || duel_setup(&[Duel::ALL[0], Duel::ALL[1]], 3, HouseRules::default()).unwrap();
    let brains = || -> Vec<_> {
        (0..2)
            .map(|at| brain(Level::Easy, 3, PlayerId::from_index(at), false))
            .collect()
    };
    let limits = Limits {
        answers: 4_000,
        windows: Windows::Live,
        from_turn: 1,
    };
    let attack = |answer: &Answer| !attack_of(answer).is_empty();
    let picked = picked(game(), &mut brains(), limits, 3, 3, |_, _, answer| {
        attack(answer)
    })
    .unwrap();
    assert!((1..=3).contains(&picked.len()));
    for spot in &picked {
        assert!(attack(&spot.chosen));
        let again = find(game(), &mut brains(), limits, spot.nth).unwrap();
        assert_eq!(again.chosen, spot.chosen);
    }
}

#[rstest]
fn a_sampled_decision_is_found_again(#[values(1, 2)] seed: u64) {
    let game = || duel_setup(&[Duel::ALL[0], Duel::ALL[1]], seed, HouseRules::default()).unwrap();
    let brains = || -> Vec<_> {
        (0..2)
            .map(|at| brain(Level::Normal, seed, PlayerId::from_index(at), false))
            .collect()
    };
    let limits = Limits {
        answers: 4_000,
        windows: Windows::Live,
        from_turn: 3,
    };
    let quota = vec![(Sort::Attack, 2.0), (Sort::Main, 2.0)];
    let sampled = sample(game(), &mut brains(), &quota, limits, seed).unwrap();
    assert!(!sampled.spots.is_empty());
    for spot in &sampled.spots {
        let again = find(game(), &mut brains(), limits, spot.nth).unwrap();
        assert_eq!(again.chosen, spot.chosen);
        assert_eq!(again.engine.decision(), spot.engine.decision());
        assert_eq!(attack_of(&again.chosen), attack_of(&spot.chosen));
    }
}
