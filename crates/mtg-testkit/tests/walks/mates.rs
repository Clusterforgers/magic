//! Goal: teammates who share a turn are alike (CR 805.4): the abilities of a permanent that wait for a step go on the stack
//! as often and in the same steps whichever player of a Two-Headed Giant team controls it, over every card with such an
//! ability on a table whose seats hold the same.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::house::HouseRules;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::Event;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{forest, giant, island};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::boards::{in_play, is_permanent};
use crate::pool::{PARTS, part, report};

/// Turns that go by after the one the table begins in: two of each team.
const TURNS: u32 = 4;

/// Whether an ability of the card waits for a step.
fn waits_for_a_step(card: &CardDefinition) -> bool {
    is_permanent(card) && format!("{:?}", card.rules).contains("StepBegins")
}

/// How often the card under `owner` put an ability on the stack, by turn and step, while nobody does anything.
fn heard(
    card: &Arc<CardDefinition>,
    owner: usize,
) -> Result<BTreeMap<(u32, String), usize>, ScriptError> {
    let mut table = Scenario::new(4)
        .house_rules(HouseRules {
            teams: Some(Teams::even(TeamMode::TwoHeadedGiant, 2, 2)),
            ..HouseRules::default()
        })
        .seed(3);
    for seat in 0..4 {
        table = table
            .battlefield(seat, [ready(giant()), ready(forest()), ready(island())])
            .hand(seat, [island(), giant()])
            .graveyard(seat, [forest(), giant()])
            .library(seat, (0..12).flat_map(|_| [forest(), giant()]));
    }
    let mut driver = Driver::from_scenario(table.battlefield(owner, [in_play(card)]).at(
        5,
        0,
        Step::Main1,
    ))?;
    let state = driver.state();
    let id = state.zone(Zone::Battlefield).iter().copied().find(|id| {
        state
            .object(*id)
            .is_some_and(|object| object.own_card().name == card.name)
    });
    // A card that stops the game short is read as far as it went.
    let _ = driver.idle_until(5 + TURNS, Step::Main1);
    let (mut turn, mut step) = (5, "Main1".to_owned());
    let mut heard = BTreeMap::new();
    for event in driver.engine().events() {
        match event {
            Event::TurnBegan { number: next, .. } => turn = *next,
            Event::StepBegan { step: next, .. } => step = format!("{next:?}"),
            Event::AbilityPutOnStack(put) if Some(put.source.id) == id => {
                *heard.entry((turn, step.clone())).or_default() += 1;
            }
            _ => {}
        }
    }
    Ok(heard)
}

/// Whether the card did anything under seat 0, and what its two games do differently.
fn unlike(card: &Arc<CardDefinition>) -> (bool, Option<String>) {
    let (Ok(first), Ok(second)) = (heard(card, 0), heard(card, 1)) else {
        return (false, None);
    };
    let wrong =
        (first != second).then(|| format!("{}\t{first:?}\tits teammate {second:?}", card.name));
    (!first.is_empty(), wrong)
}

#[rstest]
fn a_step_is_the_same_for_both_players_of_a_team(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards: Vec<_> = part(at)
        .into_iter()
        .filter(|card| waits_for_a_step(card))
        .collect();
    let (spoke, found): (Vec<bool>, Vec<Option<String>>) = cards.iter().map(unlike).unzip();
    let found: Vec<String> = found.into_iter().flatten().collect();
    let spoke = spoke.into_iter().filter(|spoke| *spoke).count();
    assert!(
        cards.len() < 10 || spoke * 3 > cards.len(),
        "{spoke} of {} cards did something",
        cards.len()
    );
    report("mates", at, cards.len(), &found);
}
