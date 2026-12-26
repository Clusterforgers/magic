//! Goal: a player who loses at the same time as another player's commander dies leaves nothing behind: the waiting triggers of the player who left are gone (CR 800.4a) before the owner is asked about the command zone (CR 903.9a), and never go on the stack; at tables of three and four seats.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_engine::choose::YesNoChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::format::Commander;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{free_creature, instant};
use mtg_testkit::commander_cards::legend;
use mtg_testkit::invariants::check_state;
use mtg_testkit::trigger_cards::with_rules;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::pid;

fn rules(json: &str) -> Vec<Ability> {
    vec![serde_json::from_str(json).unwrap()]
}

#[rstest]
fn the_triggers_of_a_player_who_died_with_a_commander_are_gone(
    #[values(3, 4)] seats: usize,
    #[values(true, false)] to_command: bool,
) -> Result<(), ScriptError> {
    let quake = with_rules(
        &instant("Quake", 0, &[]),
        rules(
            r#"{"Spell":{"effects":[{"DealDamage":{"to":{"Each":[{"Type":"Creature"}]},"amount":3}},{"DealDamage":{"to":"EachPlayer","amount":3}}]}}"#,
        ),
    );
    // The damage that kills it would cost each other player life.
    let mourner = with_rules(
        &free_creature("Mourner", 1, 1),
        rules(
            r#"{"Triggered":{"when":{"Batch":{"DealsDamage":{"source":[],"to":"This"}}},"effects":[{"LoseLife":{"who":"Opponents","amount":5}}]}}"#,
        ),
    );
    let last = seats - 1;
    let mut scenario = Scenario::new(seats)
        .format(Arc::new(Commander))
        .commanders(0, [legend("Cmd", 0, &[], 2, 2)])
        .hand(0, [quake])
        .battlefield(last, [ready(mourner)])
        .life(last, 2);
    for seat in 0..seats {
        scenario = scenario.library(seat, vec![free_creature("Page", 1, 1); 4]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    let life = driver.state().player(pid(0)).unwrap().life();
    driver.cast("Cmd")?;
    let mut asked = false;
    for _ in 0..60 {
        check_state(driver.state()).unwrap();
        match &driver.decision()?.kind {
            DecisionKind::Priority(_) if driver.state().stack().is_empty() => {
                if driver.state().zone(Zone::Hand(pid(0))).is_empty() {
                    break;
                }
                driver.cast("Quake")?;
            }
            DecisionKind::Priority(_) => {
                driver.pass()?;
            }
            DecisionKind::YesNo(_) => {
                asked = true;
                assert!(!driver.state().is_alive(pid(last)));
                let waiting = driver.state().pending_triggers();
                assert_eq!(waiting.len(), 0, "the Mourner's trigger left with it");
                driver.answer(Answer::YesNo(YesNoChoice(to_command)))?;
            }
            _ => {
                driver.answer_passively()?;
            }
        }
    }
    assert!(asked, "the owner is asked about the commander");
    let state = driver.state();
    assert_eq!(state.pending_triggers().len(), 0);
    assert_eq!(state.player(pid(0)).unwrap().life(), life - 3);
    assert_eq!(
        state.zone(Zone::Command(pid(0))).len(),
        usize::from(to_command)
    );
    Ok(())
}
