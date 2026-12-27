//! Goal: a card or an ability that Normal used at one of the bench's tables is still used there: the ratchet
//! `tests/fixtures/unplayed.tsv` keeps what it made of the most played cards (`docs/bots.md`, Unplayed).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use mtg_testkit::brain::{Level, SeatBrain, brain, paced_brain};
use mtg_testkit::unplayed::{Made, Printed, made, popular, ratchet_file};
use rstest::rstest;

use crate::common::pid;

/// The parts the cards are played in: each holds every so many-th card, from the most played to the least.
const PARTS: usize = 130;

/// The bot the ratchet is written for, and three opponents.
fn seats() -> Vec<Box<dyn SeatBrain>> {
    let others = (1..4).map(|at| {
        brain(
            Level::Normal,
            at + 1,
            pid(usize::try_from(at).unwrap()),
            false,
        )
    });
    std::iter::once(paced_brain(Level::Normal, 1, pid(0)))
        .chain(others)
        .collect()
}

/// Plays the cards of `part` again and tells what the bot no longer does with them.
fn lost(part: usize) -> Vec<String> {
    let cards: BTreeMap<String, Printed> = popular(usize::MAX)
        .unwrap()
        .into_iter()
        .map(|card| (card.name.clone(), card))
        .collect();
    let lines = std::fs::read_to_string(ratchet_file()).unwrap();
    let mut lost = Vec::new();
    for line in lines.lines().skip(part).step_by(PARTS) {
        let then = Made::read(line).unwrap();
        // A card the engine no longer proves is told by the ratchet of the cards.
        if let Some(card) = cards.get(&then.name) {
            lost.extend(then.lost(&made(card, &seats).unwrap()));
        }
    }
    lost
}

fn check(part: usize) {
    let lost = lost(part);
    assert!(
        lost.is_empty(),
        "{}\n`WHY='<name>' cargo run --release -p mtg-testkit --example unplayed 5000` shows what the bot makes of a card; \
         when it is right to hold it now, `RATCHET=1` with the same command writes the file again",
        lost.join("\n")
    );
}

/// Ten of the parts, a few of them in each gate (`scripts/seed-slices.txt`).
#[rstest]
fn a_card_once_used_is_used(#[values(0, 1, 2, 3, 4, 5, 6, 7, 8, 9)] part: usize) {
    check(part);
}

/// The other parts (`scripts/slow-tests.txt`).
#[rstest]
fn every_card_once_used_is_used(
    #[values(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5, 6, 7, 8, 9)] ones: usize,
) {
    check(10 * tens + ones);
}
