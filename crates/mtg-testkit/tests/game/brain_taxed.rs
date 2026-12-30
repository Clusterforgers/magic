//! Goal: a target that costs more than the seat can pay is none for a bot: the spell goes at the next best or stays in
//! hand, and no cast is begun and taken back again and again.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::keyword::Keyword;
use mtg_engine::Event;
use mtg_engine::decision::{Answer, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::cards::{free_creature, keyworded};
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// Seat 0's turn with Murder in hand, `swamps` and `life`, against `taxed` and a creature of `other` power and toughness:
/// how often it casts Murder and has a cast taken back, and who is left on the other side.
fn plays(
    level: Level,
    taxed: &str,
    (swamps, life): (usize, i32),
    other: Option<i32>,
) -> ((usize, usize), Vec<String>) {
    let other = other.map(|size| free_creature("Ogre", size, size));
    let theirs = [Some(card(taxed).unwrap()), other].into_iter().flatten();
    // Nothing gets past them.
    let walls = ["Wall A", "Wall B"].map(|name| keyworded(name, 0, 9, &[Keyword::Reach]));
    let table = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .life(0, life)
        .hand(0, [card("Murder").unwrap()])
        .battlefield(0, (0..swamps).map(|_| ready(card("Swamp").unwrap())))
        .battlefield(0, walls.map(ready))
        .battlefield(1, theirs.map(ready))
        .library(0, (0..9).map(|_| free_creature("Card", 1, 1)))
        .library(1, (0..9).map(|_| free_creature("Card", 1, 1)));
    let mut driver = Driver::from_scenario(table).unwrap();
    let mut bot = brain(level, 1, pid(0), false);
    let mut casts = 0;
    while driver.state().turn().number() == 5 {
        let decision = driver.decision().unwrap().clone();
        let answer = if decision.player == pid(0) {
            bot.choose(&decision, Some(driver.engine()))
        } else {
            Driver::passive_answer(&decision)
        };
        let cast = matches!(&answer, Answer::Priority(PriorityAction::CastSpell(_)));
        casts += usize::from(cast);
        driver.answer(answer).unwrap();
    }
    let events = driver.engine().events().iter();
    let back = events.filter(|event| matches!(event, Event::AnnouncementRewound { .. }));
    let casts = (casts, back.count());
    let left = [taxed, "Ogre"]
        .into_iter()
        .filter(|name| driver.id_of(name).is_ok())
        .map(str::to_owned);
    (casts, left.collect())
}

#[rstest]
#[case::the_mana_is_there("Elderwood Scion", (5, 20), Some(3), 1, &["Ogre"])]
#[case::the_mana_is_short("Elderwood Scion", (3, 20), Some(3), 1, &["Elderwood Scion"])]
#[case::nothing_else_to_hit("Elderwood Scion", (3, 20), None, 0, &["Elderwood Scion"])]
#[case::the_life_is_short("Terror of the Peaks", (3, 2), Some(3), 1, &["Terror of the Peaks"])]
fn a_target_out_of_reach_is_none(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[case] taxed: &str,
    #[case] seat: (usize, i32),
    #[case] other: Option<i32>,
    #[case] casts: usize,
    #[case] left: &[&str],
) {
    let (casts_and_back, still) = plays(level, taxed, seat, other);
    let still: Vec<&str> = still.iter().map(String::as_str).collect();
    // The search of Hard may keep the spell for the better target until its mana is there.
    let kept = casts_and_back == (0, 0) && still == [taxed, "Ogre"];
    if level == Level::Hard && left == [taxed] && kept {
        return;
    }
    assert_eq!((casts_and_back, still), ((casts, 0), left.to_vec()));
}
