//! Goal: the most X is found at once on a table full of artifacts that can each make mana or help pay (Inspiring Statuary beside a score of different mana rocks), it counts each of them for the better of the two, and that much is paid; at tables of two to four seats.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_engine::choose::{NumberChoice, Target, TargetChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::turn::Step;
use mtg_testkit::cards::{forest, island, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::pid;

/// Rocks no two of which make mana the same way, with what each is worth to a spell: its mana, or {1} as it helps.
const ROCKS: [(&str, u32); 19] = [
    ("Inspiring Statuary", 1),
    ("Azorius Signet", 1),
    ("Boros Signet", 1),
    ("Dimir Signet", 1),
    ("Sky Diamond", 1),
    ("Marble Diamond", 1),
    ("Charcoal Diamond", 1),
    ("Star Compass", 1),
    ("Chromatic Lantern", 1),
    ("Coalition Relic", 1),
    ("Commander's Sphere", 1),
    ("Fellwar Stone", 1),
    ("Gilded Lotus", 3),
    ("Hedron Archive", 2),
    ("Mind Stone", 1),
    ("Sol Ring", 2),
    ("Thought Vessel", 1),
    ("Thran Dynamo", 3),
    ("Worn Powerstone", 2),
];

/// An artifact that does nothing but help pay.
fn plain_artifact() -> Arc<CardDefinition> {
    Arc::new(CardDefinition::new("Paperweight").with_type(CardType::Artifact))
}

#[rstest]
#[case::the_statuary_alone(1, 0)]
#[case::six_rocks(6, 3)]
#[case::every_rock(ROCKS.len(), 0)]
#[case::every_rock_and_a_dozen_that_make_nothing(ROCKS.len(), 12)]
fn the_most_x_counts_each_artifact_once(
    #[case] rocks: usize,
    #[case] plain: u32,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut table: Vec<_> = ROCKS[..rocks]
        .iter()
        .map(|(name, _)| ready(card(name).unwrap()))
        .collect();
    table.extend((0..plain).map(|_| ready(plain_artifact())));
    table.extend([ready(swamp()), ready(forest()), ready(island())]);
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .battlefield(0, table)
        .hand(0, [card("Villainous Wealth").unwrap()]);
    for seat in 0..seats {
        scenario = scenario.library(seat, vec![island(); 60]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    let worth = plain + ROCKS[..rocks].iter().map(|(_, worth)| worth).sum::<u32>();
    driver.begin_cast("Villainous Wealth")?;
    let mut asked = None;
    for _ in 0..8 {
        let answer = match &driver.decision()?.kind {
            DecisionKind::ChooseNumber(options) => {
                asked = options.max;
                Answer::ChooseNumber(NumberChoice::Number(options.max.unwrap()))
            }
            DecisionKind::ChooseTargets(_) => {
                Answer::ChooseTargets(TargetChoice::Targets(vec![Target::Player(pid(1))]))
            }
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => break,
        };
        driver.answer(answer)?;
    }
    assert_eq!(asked, Some(worth), "the lands pay {{B}}{{G}}{{U}}");
    assert_eq!(driver.state().stack().len(), 1, "it is cast for that X");
    Ok(())
}
