//! Goal: each axis of the playing style tells the bot that has its habit from the one that has not, over few real games; and over games made up, few of them pull a value to the middle, more of the same make it surer and never turn it, games that disagree make it unsure, a game that shows nothing counts for nothing, and no axis shows before enough games.

use std::collections::BTreeMap;

use mtg_protocol::rest::{StatKey, StyleKey, StyleValue};
use mtg_stats::{FACTS_VERSION, GAMES_FOR_A_STYLE, GameFacts, SeatFacts, style};
use proptest::prelude::*;
use rstest::rstest;

use crate::common::on_cores;
use crate::contrasts::{contrasts, error, halves, mean, play, readings};

/// Games each pair of bots plays: enough for the axis to be far beyond chance, by the measurement of the example.
const GAMES: usize = 8;

/// The same for the axis whose readings lie closest together: 250 games put its bots 8 to 10 errors apart.
const GAMES_OF_FOCUS: usize = 80;

/// The same for the axis read of the winner alone, where one of the bots may win few games.
const GAMES_OF_PACE: usize = 16;

#[rstest]
fn an_axis_tells_the_bot_with_the_habit_from_the_one_without(
    #[values(
        StyleKey::Attack,
        StyleKey::Pace,
        StyleKey::Focus,
        StyleKey::Answers,
        StyleKey::Size
    )]
    axis: StyleKey,
) {
    let (name, _, low, high) = contrasts()
        .into_iter()
        .find(|(_, about, ..)| *about == axis)
        .expect("an axis without a proof is no axis");
    let games = match axis {
        StyleKey::Focus => GAMES_OF_FOCUS,
        StyleKey::Pace => GAMES_OF_PACE,
        _ => GAMES,
    };
    let played = on_cores(games, |at| play(&low, &high, 900 + at as u64, 4));
    let (low, high) = readings(axis, &played);
    let apart = (mean(&high) - mean(&low)) / error(&high).hypot(error(&low));
    let told = format!(
        "{name}: {axis:?} {:+.2} and {:+.2}, {apart:.1} errors apart",
        mean(&low),
        mean(&high)
    );
    assert!(apart > 2.0, "{told}");
    // Every other game of either bot puts it on the same side of the middle between them as the rest do.
    let cut = f64::midpoint(mean(&high), mean(&low));
    for games in [&low, &high] {
        assert_eq!(halves(games, cut, games.len()), (1, 1), "{told}");
    }
}

/// A game in which `sent` of ten creatures that could attack did.
fn game(sent: i32) -> GameFacts {
    GameFacts {
        version: FACTS_VERSION,
        ended: true,
        turns: 20,
        skipped: 0,
        teams: None,
        seats: vec![SeatFacts {
            values: BTreeMap::from([(StatKey::Attacks, sent), (StatKey::AttacksLeft, 10 - sent)]),
            ..SeatFacts::default()
        }],
    }
}

fn attack(sent: &[i32]) -> Option<StyleValue> {
    let games: Vec<GameFacts> = sent.iter().map(|sent| game(*sent)).collect();
    let played: Vec<(&GameFacts, usize)> = games.iter().map(|game| (game, 0)).collect();
    style(&played)
        .axes
        .into_iter()
        .find(|axis| axis.key == StyleKey::Attack)
}

#[rstest]
#[case::bold(10)]
#[case::careful(2)]
fn more_games_of_the_same_go_further_from_the_middle_and_surer(#[case] sent: i32) {
    let enough = usize::try_from(GAMES_FOR_A_STYLE).unwrap();
    let values: Vec<StyleValue> = [enough, 2 * enough, 8 * enough]
        .into_iter()
        .map(|games| attack(&vec![sent; games]).unwrap())
        .collect();
    let side = (sent - 6).signum();
    for pair in values.windows(2) {
        assert!(pair[1].value * side > pair[0].value * side, "{values:?}");
        assert!(pair[1].sure >= pair[0].sure, "{values:?}");
    }
    assert!(
        values[0].value * side < 70,
        "few games are pulled in: {values:?}"
    );
    assert!(
        values[2].value * side > 80 && values[2].sure == 100,
        "{values:?}"
    );
}

#[test]
fn games_that_disagree_are_not_sure_of_a_side() {
    let torn = attack(&[10, 2, 10, 2, 10, 2, 10]).unwrap();
    let agreed = attack(&[8; 7]).unwrap();
    assert!(torn.sure < 50, "{torn:?}");
    assert!(agreed.sure > torn.sure, "{agreed:?}");
}

#[test]
fn no_axis_shows_before_enough_games_that_say_something() {
    let enough = usize::try_from(GAMES_FOR_A_STYLE).unwrap();
    assert!(attack(&vec![10; enough - 1]).is_none());
    let games: Vec<GameFacts> = (0..enough).map(|_| game(10)).collect();
    let mut played: Vec<(&GameFacts, usize)> = games.iter().map(|game| (game, 0)).collect();
    let told = style(&played);
    assert_eq!(told.needed, GAMES_FOR_A_STYLE);
    // Only attacks were made up, so nothing is said of the rest.
    assert_eq!(told.axes.len(), 1);
    let mut empty = game(0);
    empty.seats[0].values.clear();
    played.push((&empty, 0));
    assert_eq!(
        style(&played),
        told,
        "a game without a chance to attack says nothing"
    );
}

proptest! {
    #[test]
    fn values_stay_in_range_and_order_does_not_matter(mut sent in prop::collection::vec(0i32..=10, 5..60)) {
        let told = attack(&sent).unwrap();
        prop_assert!((-100..=100).contains(&told.value) && told.sure <= 100);
        prop_assert_eq!(told.games as usize, sent.len());
        sent.reverse();
        let back = attack(&sent).unwrap();
        prop_assert!((back.value - told.value).abs() <= 1 && back.sure.abs_diff(told.sure) <= 1);
    }
}
