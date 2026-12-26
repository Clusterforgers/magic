//! Goal: equal triggers of equal cards ask for no order when every order gives the same result, held by playing each such effect in both orders from cards that differ in name alone, a target player chosen for each as it goes on the stack among them; a target among permanents, an amount shared among targets, an "if", a limit, an amount that is counted, an effect on its own source, sources that deal damage and look different, causes the effect reads and a different trigger among them keep the question; another player's trigger never stands between them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use common::pid;
use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::refs::Targetable;
use mtg_engine::Answer;
use mtg_engine::Event;
use mtg_engine::choose::YesNoChoice;
use mtg_engine::decision::{DecisionKind, PayChoice};
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{burn, free_creature, gain_life, mountain, twin_burn};
use mtg_testkit::trigger_cards::{aimed_at, sized_creature_with, trigger, watcher, when};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;
use serde_json::{Value, json};

/// What the watchers of a table wait for.
#[derive(Debug, Clone, Copy)]
enum Wait {
    /// A creature dies.
    Death,
    /// An opponent casts a spell.
    Spell,
}

/// "Whenever ...: effects", as the card language writes the effects.
fn rule(wait: Wait, effects: &Value) -> Ability {
    // Effects that name a target aim it at a player.
    let targets = effects.to_string().contains("Target");
    let effects: Vec<Effect> = serde_json::from_value(effects.clone()).unwrap();
    let on = match wait {
        Wait::Death => when::any_creature_dies(),
        Wait::Spell => when::opponent_casts(),
    };
    if targets {
        aimed_at(trigger(on, effects), Targetable::Player)
    } else {
        trigger(on, effects)
    }
}

/// Seat 1 controls a creature for each of `watchers` (its name, its size, its rule); seat 0 kills one victim, or one
/// victim of each seat with `two`. Everything up to the first question about the triggers has been played.
fn table(watchers: &[(&str, i32, Ability)], two: bool, own: bool) -> Result<Driver, ScriptError> {
    let theirs = watchers
        .iter()
        .map(|(name, size, rule)| {
            ready(sized_creature_with(name, *size, *size, vec![rule.clone()]))
        })
        .chain([ready(free_creature("Victim", 1, 1))]);
    let mut mine: Vec<_> = (0..3).map(|_| ready(mountain())).collect();
    mine.push(ready(free_creature("Own victim", 1, 1)));
    if own {
        let gain = vec![gain_life(1)];
        mine.push(ready(watcher("Mine", when::any_creature_dies(), gain)));
    }
    let spell = if two {
        twin_burn("Bolt")
    } else {
        burn("Bolt", 3)
    };
    let scenario = Scenario::new(2)
        .hand(0, [spell])
        .battlefield(0, mine)
        .battlefield(1, theirs);
    let mut driver = Driver::from_scenario(scenario)?;
    let mut targets = vec![driver.target_named("Victim")?];
    if two {
        targets.push(driver.target_named("Own victim")?);
    }
    driver.begin_cast("Bolt")?;
    for target in targets {
        driver.choose_targets(&[target])?;
    }
    driver.answer(Answer::PayMana(PayChoice::Auto))?;
    Ok(driver)
}

/// How a game ended up: the lives, the cards in hands, graveyards and libraries, and the permanents that watch nothing.
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    lives: Vec<i32>,
    cards: Vec<[usize; 3]>,
    permanents: Vec<String>,
}

/// Plays until the stack is empty, seat 1 saying yes and seat 0 no; answers whether an order was asked for, and
/// orders by `order` where it was.
fn finish(driver: &mut Driver, order: &[usize]) -> Result<(bool, Outcome), ScriptError> {
    let mut asked = false;
    loop {
        let decision = driver.decision()?.clone();
        match decision.kind {
            DecisionKind::OrderTriggers(_) => {
                asked = true;
                driver.order_triggers(order)?;
            }
            DecisionKind::YesNo(_) => {
                driver.answer(Answer::YesNo(YesNoChoice(decision.player == pid(1))))?;
            }
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => break,
            _ => {
                driver.answer_passively()?;
            }
        }
    }
    let state = driver.state();
    let held = |seat: usize, zone: fn(mtg_core::ids::PlayerId) -> Zone| {
        let zone = zone(pid(seat));
        state.objects().filter(|o| o.zone() == zone).count()
    };
    let mut permanents: Vec<String> = state
        .objects()
        .filter(|o| o.zone() == Zone::Battlefield && !o.card().name.starts_with("Twin"))
        .map(|o| o.card().name.clone())
        .collect();
    permanents.sort();
    let outcome = Outcome {
        lives: (0..2)
            .map(|seat| state.player(pid(seat)).unwrap().life())
            .collect(),
        cards: (0..2)
            .map(|seat| {
                [
                    held(seat, Zone::Hand),
                    held(seat, Zone::Graveyard),
                    held(seat, Zone::Library),
                ]
            })
            .collect(),
        permanents,
    };
    Ok((asked, outcome))
}

#[rstest]
#[case::soul_warden(Wait::Death, json!([{"GainLife": {"amount": 1}}]))]
#[case::souls_attendant(Wait::Death, json!([{"May": {"effects": [{"GainLife": {"amount": 1}}]}}]))]
#[case::zulaport_cutthroat(Wait::Death, json!([{"LoseLife": {"who": "Opponents", "amount": 1}}, {"GainLife": {"amount": 1}}]))]
#[case::impact_tremors(Wait::Death, json!([{"DealDamage": {"to": "Opponents", "amount": 1}}]))]
#[case::a_card_for_each(Wait::Death, json!([{"Draw": {"who": "EachPlayer"}}]))]
#[case::mill(Wait::Death, json!([{"Mill": {"who": "Opponents", "count": 2}}]))]
#[case::a_token(Wait::Death, json!([{"CreateToken": {"token": {"Named": "treasure"}}}]))]
#[case::blood_artist(Wait::Death, json!([{"LoseLife": {"who": {"Target": 0}, "amount": 1}}, {"GainLife": {"amount": 1}}]))]
#[case::rhystic_study(Wait::Spell, json!([{"Pay": {"who": "Triggering", "cost": "{1}", "unpaid": [{"May": {"effects": [{"Draw": {}}]}}]}}]))]
#[case::a_spell_that_costs_life(Wait::Spell, json!([{"LoseLife": {"who": "Triggering", "amount": 2}}]))]
fn equal_triggers_ask_for_no_order_and_every_order_ends_the_same(
    #[case] wait: Wait,
    #[case] effects: Value,
    #[values(2, 3)] copies: usize,
    #[values(1, 4)] size: i32,
) -> Result<(), ScriptError> {
    let play = |names: &[&str], order: &[usize]| {
        // One of them is of another size: what it looks like matters to damage and to what it may target, whose sources stay equal here.
        let read = effects.to_string();
        let damage = read.contains("DealDamage") || read.contains("Target");
        let watchers: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(at, name)| {
                let size = if at == 0 || damage { 1 } else { size };
                (*name, size, rule(wait, &effects))
            })
            .collect();
        let mut driver = table(&watchers, false, false)?;
        finish(&mut driver, order)
    };
    let (asked, same) = play(&["Twin"; 3][..copies], &[])?;
    assert!(!asked, "{effects} asks for an order");
    let apart = &["Twin A", "Twin B", "Twin C"][..copies];
    let orders: &[&[usize]] = match copies {
        2 => &[&[0, 1], &[1, 0]],
        _ => &[
            &[0, 1, 2],
            &[0, 2, 1],
            &[1, 0, 2],
            &[1, 2, 0],
            &[2, 0, 1],
            &[2, 1, 0],
        ],
    };
    for order in orders {
        let (asked, outcome) = play(apart, order)?;
        assert!(asked, "cards of two names are the controller's to order");
        assert_eq!(outcome, same, "{effects} in the order {order:?}");
    }
    Ok(())
}

/// The rule every watcher of the cases below has, less what the case adds.
fn gain(more: &Value) -> Ability {
    let mut rule =
        serde_json::to_value(rule(Wait::Death, &json!([{"GainLife": {"amount": 1}}]))).unwrap();
    for (key, value) in more.as_object().unwrap() {
        rule["Triggered"][key] = value.clone();
    }
    serde_json::from_value(rule).unwrap()
}

fn does(effects: &Value) -> Ability {
    gain(&json!({ "effects": effects }))
}

#[rstest]
#[case::a_target_among_permanents(gain(&json!({"targets": [{"what": {"Object": [{"Type": "Creature"}, "Other"]}}], "effects": [{"GainLife": {"amount": 1}}]})), 1, false)]
#[case::a_shared_amount(gain(&json!({"targets": [{"what": "Player", "bounds": {"min": 1, "max": 2}, "divide": 2}], "effects": [{"GainLife": {"amount": 1}}]})), 1, false)]
#[case::an_if_the_first_can_change(gain(&json!({"if": {"Compare": {"left": {"Life": "You"}, "op": "Le", "right": 20}}})), 1, false)]
#[case::a_limit(gain(&json!({"limit": "OncePerTurn"})), 1, false)]
#[case::a_counted_amount(does(&json!([{"GainLife": {"amount": {"Life": "You"}}}])), 1, false)]
#[case::a_counter_on_itself(does(&json!([{"PutCounters": {"on": "This", "counter": "+1/+1"}}])), 1, false)]
#[case::damage_as_much_as_its_power(does(&json!([{"DealDamage": {"to": "Opponents", "amount": {"Stat": {"of": "This", "stat": "Power"}}}}])), 1, false)]
#[case::a_payment_as_large_as_its_power(does(&json!([{"Pay": {"cost": "{1}", "times": {"Stat": {"of": "This", "stat": "Power"}}, "unpaid": [{"Draw": {}}]}}])), 1, false)]
#[case::damage_of_sources_that_differ(does(&json!([{"DealDamage": {"to": "Opponents", "amount": 1}}])), 2, false)]
#[case::causes_the_effect_reads(does(&json!([{"LoseLife": {"who": "Triggering", "amount": 1}}])), 1, true)]
#[case::permanents_it_chooses(does(&json!([{"Proliferate": {}}])), 1, false)]
fn whatever_an_order_can_change_is_still_asked(
    #[case] rule: Ability,
    #[case] second_size: i32,
    #[case] two_deaths: bool,
) -> Result<(), ScriptError> {
    let watchers = [("Twin", 1, rule.clone()), ("Twin", second_size, rule)];
    let mut driver = table(&watchers, two_deaths, false)?;
    while !matches!(driver.decision()?.kind, DecisionKind::OrderTriggers(_)) {
        assert!(!driver.state().stack().is_empty(), "no order was asked for");
        driver.pass()?;
    }
    Ok(())
}

#[test]
fn a_different_trigger_among_equal_ones_keeps_the_question() -> Result<(), ScriptError> {
    let one = does(&json!([{"GainLife": {"amount": 1}}]));
    let other = does(&json!([{"GainLife": {"amount": 2}}]));
    for watchers in [
        [
            ("Twin", 1, one.clone()),
            ("Twin", 1, one.clone()),
            ("Twin", 1, other.clone()),
        ],
        [
            ("Twin", 1, one.clone()),
            ("Twin", 1, other),
            ("Twin", 1, one),
        ],
    ] {
        let (asked, _) = finish(&mut table(&watchers, false, false)?, &[2, 0, 1])?;
        assert!(asked);
    }
    Ok(())
}

#[rstest]
#[case::one_death(false, 2)]
#[case::two_deaths_at_once(true, 4)]
fn several_events_at_once_ask_nothing_and_another_players_triggers_stay_below_them_all(
    #[case] two: bool,
    #[case] theirs: usize,
) -> Result<(), ScriptError> {
    let one = does(&json!([{"GainLife": {"amount": 1}}]));
    let mut driver = table(&[("Twin", 1, one.clone()), ("Twin", 1, one)], two, true)?;
    let mut events = Vec::new();
    while driver.state().stack().len() <= 1 {
        events.extend(driver.pass()?);
    }
    let put: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            Event::AbilityPutOnStack(put) => Some(put.controller.index()),
            _ => None,
        })
        .collect();
    let mine = theirs / 2;
    let expected: Vec<usize> = (0..mine).map(|_| 0).chain((0..theirs).map(|_| 1)).collect();
    assert_eq!(put, expected);
    let (asked, outcome) = finish(&mut driver, &[])?;
    assert!(!asked);
    let gained = |count: usize| 20 + i32::try_from(count).unwrap();
    assert_eq!(outcome.lives, [gained(mine), gained(theirs)]);
    Ok(())
}
