//! Goal: a control of a player that lasts while one spell resolves (Word of Command): at tables of two and three seats
//! its caster answers for the opponent while the chosen card is played and again while it resolves, the opponent answers
//! for themselves before and between, and a card that can't be played leaves
//! no control behind.
#![allow(clippy::unwrap_used)]

use mtg_core::ids::PlayerId;
use mtg_engine::choose::CardsChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{forest, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_answer, cle_card, cle_table};
use crate::common::{names, pid};

/// Who answered a question asked of seat 1 while a spell was resolving, by the name of the question; and who answered it
/// at any other time.
#[derive(Default)]
struct Asked {
    resolving: Vec<PlayerId>,
    between: Vec<PlayerId>,
}

/// Seat 0 casts Word of Command at seat 1, whose hand is `held`, with `lands` Forests of its own.
fn command(seats: usize, held: &str, lands: usize) -> Result<(Driver, Asked), ScriptError> {
    let table = cle_table(seats, 3, vec![cle_card("word_of_command")])
        .hand(1, [card(held).unwrap()])
        .battlefield(1, (0..lands).map(|_| ready(forest())))
        .battlefield(2 - usize::from(seats == 2), [ready(swamp())]);
    let mut driver = Driver::from_scenario(table)?;
    driver.begin_cast("Word of Command")?;
    let mut asked = Asked::default();
    for _ in 0..200 {
        let decision = driver.decision()?.clone();
        let state = driver.state();
        if matches!(decision.kind, DecisionKind::Priority(_)) && state.stack().is_empty() {
            return Ok((driver, asked));
        }
        // Whoever is asked for seat 1: the engine shows its questions to the player who controls it now.
        let by = state.player_controller(pid(1));
        if state.resolving().is_some() {
            asked.resolving.push(by);
        } else if matches!(decision.kind, DecisionKind::Priority(_)) {
            asked.between.push(by);
        }
        match decision.kind {
            DecisionKind::ChooseTargets(options) if options.legal.len() > 1 => {
                let foe = driver.target_player(1);
                driver.choose_targets(&[foe])?;
            }
            DecisionKind::ChooseCards(options) if !options.from.is_empty() => {
                let first = options.from[..1].to_vec();
                driver.answer(Answer::ChooseCards(CardsChoice(first)))?;
            }
            _ => cle_answer(&mut driver)?,
        }
    }
    Err(ScriptError::Stuck("Word of Command".into()))
}

/// A sorcery is cast and drawn for; a land can't be played on the turn of another player (CR 305.3), nor a spell without
/// its mana.
#[rstest]
#[case::a_spell("Harmonize", 4, Zone::Graveyard(pid(1)), true)]
#[case::a_land_on_the_turn_of_another("Swamp", 0, Zone::Hand(pid(1)), false)]
#[case::too_dear("Harmonize", 1, Zone::Hand(pid(1)), false)]
fn cle6_the_chosen_card_is_played(
    #[case] held: &str,
    #[case] lands: usize,
    #[case] ends: Zone,
    #[case] sorcery_waits: bool,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let (driver, asked) = command(seats, held, lands)?;
    assert!(names(driver.state(), ends).iter().any(|name| name == held));
    if sorcery_waits {
        assert!(asked.resolving.contains(&pid(0)));
    }
    assert!(asked.between.iter().all(|by| *by == pid(1)));
    assert_eq!(driver.state().player_controller(pid(1)), pid(1));
    Ok(())
}
