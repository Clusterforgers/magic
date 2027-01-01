//! Goal: teammates who share a turn are alike (CR 805.4): the abilities of a permanent that wait for a step go on the stack
//! as often and in the same steps whichever player of a Two-Headed Giant team controls it, over every card with such an
//! ability on a table whose seats hold the same. And what such an ability of the other team does to each of them follows
//! what that player has: with the boards of the two exchanged, what happens to them is exchanged too.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::Event;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{forest, giant, island};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::accepted::MIXED;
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

/// What a teammate has when the walk of the exchanged boards is over: the cards in hand, library, graveyard and play.
type Holding = [usize; 4];

/// What the teammates 0 and 1 have, and the life of their team, after a turn of theirs with `card` under seat 2: the
/// first of `boards` lies before seat 0. A board is a number of lands, creatures and cards in the hand.
fn after(
    card: &Arc<CardDefinition>,
    boards: [[usize; 3]; 2],
) -> Result<([Holding; 2], i32), ScriptError> {
    let mut table = Scenario::new(4)
        .house_rules(HouseRules {
            teams: Some(Teams::even(TeamMode::TwoHeadedGiant, 2, 2)),
            ..HouseRules::default()
        })
        .seed(3);
    for (seat, [lands, creatures, cards]) in boards.into_iter().chain([[2, 1, 2]; 2]).enumerate() {
        table = table
            .battlefield(seat, (0..lands).map(|_| ready(forest())))
            .battlefield(seat, (0..creatures).map(|_| ready(giant())))
            .hand(seat, (0..cards).map(|_| island()))
            .library(seat, (0..12).map(|_| island()));
    }
    let table = table.battlefield(2, [in_play(card)]).at(4, 3, Step::End);
    let mut driver = Driver::from_scenario(table)?;
    driver.idle_until(5, Step::End)?;
    let _ = driver.idle_until(6, Step::Upkeep);
    let state = driver.state();
    let held = |seat: u64| {
        let player = PlayerId(seat);
        let zones = [
            Zone::Hand(player),
            Zone::Library(player),
            Zone::Graveyard(player),
        ];
        let [hand, library, graveyard] = zones.map(|zone| state.zone(zone).len());
        let on_board = (state.zone(Zone::Battlefield).iter())
            .filter(|id| state.object(**id).unwrap().owner() == player)
            .count();
        [hand, library, graveyard, on_board]
    };
    let life = state
        .player(PlayerId(0))
        .map_or(0, mtg_engine::player::Player::life);
    Ok(([held(0), held(1)], life))
}

/// What `card` does to a team whose boards are exchanged beyond the exchange.
fn mixed(card: &Arc<CardDefinition>) -> Option<String> {
    let boards = [[4, 0, 3], [1, 2, 1]];
    let (one, life) = after(card, boards).ok()?;
    let (mut other, again) = after(card, [boards[1], boards[0]]).ok()?;
    other.reverse();
    (one != other || life != again).then(|| {
        format!(
            "{}\t{one:?} with {life} life\texchanged {other:?} with {again}",
            card.name
        )
    })
}

#[rstest]
fn what_a_step_does_to_a_teammate_follows_their_own_board(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards: Vec<_> = part(at)
        .into_iter()
        .filter(|card| {
            waits_for_a_step(card) && !(MIXED.iter()).any(|(_, names)| names.contains(&&*card.name))
        })
        .collect();
    let found: Vec<String> = cards.iter().filter_map(mixed).collect();
    report("mixed", at, cards.len(), &found);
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
